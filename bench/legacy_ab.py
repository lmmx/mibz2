#!/usr/bin/env python3
"""Plan a paired release comparison between two `ab` harness generations.

A release comparison runs the newer tag's `ab` and the older tag's `ab` side by side, each
arm a child process of its own release's executable (`ARM@EXE`). The current driver
validates every external executable with `ab validate --arms ARM`, and accepts only the
exact `ab validate/1` reply with exit status 0. Releases tagged before that protocol (up to
0.5.28) answer `validate` with their usage text and exit status 0, so the current driver
refuses them, correctly: an exit status alone proves nothing.

The compatibility path below mirrors `.github/workflows/bench.yml`'s LEGACY_AB_BASE. The
older release's own driver runs the comparison with both builds as `ARM@EXE` children, so
every child, the pinning, the held spinner and the rows are produced exactly as the current
driver would produce them for an external arm. It is taken only when all of these hold,
and every other case fails before any time is spent:

  1. the newer executable accepts the arm under the exact `ab validate/1` protocol (a
     newer executable that itself predates the protocol keeps driving, as it always did,
     after the same probe run below proves both builds decode one input identically);
  2. the older executable does not speak that protocol at all (its bytes lack the marker),
     so a current harness that rejects an arm is never routed around;
  3. a probe run by the older driver itself, one round of both builds as `ARM@EXE`
     children on one small input, records exactly one successful row for each build, each
     with the input's true size and the same output hash. The older driver exits 0 even
     when a child failed, so only its rows count, never its exit status.

    legacy_ab.py plan NEW_AB OLD_AB ARM [--work DIR]
        prints one line: MODE DRIVER ARMS RELABEL
        MODE is `current` or `legacy`; RELABEL is the arm label to rename to ARM after the
        run (`-` when none)
    legacy_ab.py relabel RUNS.jsonl FROM TO
        renames the `arm` of every row labelled FROM to TO, in place
"""

import argparse
import bz2
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

PROTOCOL = ("ab validate/1 serial", "ab validate/1 parallel")
MARKER = b"ab validate/1"
PROBE_TIMEOUT = 120


class Refused(Exception):
    """The comparison cannot be planned; the message says why."""


def _run(argv, timeout=PROBE_TIMEOUT):
    try:
        return subprocess.run(argv, capture_output=True, text=True, timeout=timeout)
    except (OSError, subprocess.TimeoutExpired) as e:
        raise Refused(f"cannot run {argv[0]}: {e}") from e


def speaks_protocol(exe: str, arm: str) -> bool:
    """True only for exit status 0 and exactly one of the protocol's two replies."""
    r = _run([exe, "validate", "--arms", arm])
    return r.returncode == 0 and r.stdout.strip() in PROTOCOL


def _carries(exe: str, needle: bytes) -> bool:
    return needle in Path(exe).read_bytes()


def _probe_input(work: Path) -> tuple[Path, int]:
    # deterministic, small, and large enough for more than one run of symbols
    raw = b"".join(f"{i * 2654435761 % 1000003:07d} record\n".encode() for i in range(20000))
    path = work / "probe.bz2"
    path.write_bytes(bz2.compress(raw, 9))
    return path, len(raw)


def _probe_rows(driver: str, labels: list[str], path: Path) -> dict:
    out = path.with_name("probe.jsonl")
    argv = [
        driver,
        "run",
        str(out),
        "--arms",
        ",".join(labels),
        "--threads",
        "1",
        "--rounds",
        "1",
        "--settle",
        "0",
        "--max-busy",
        "64",
        str(path),
    ]
    r = _run(argv)
    rows = []
    if out.exists():
        for line in out.read_text().splitlines():
            try:
                rows.append(json.loads(line))
            except ValueError:
                pass
    by = {}
    for label in labels:
        mine = [x for x in rows if isinstance(x, dict) and x.get("arm") == label]
        if len(mine) != 1:
            raise Refused(
                f"the driver recorded {len(mine)} rows for {label} (exit {r.returncode}): "
                f"{(r.stderr or r.stdout).strip()[-300:]}"
            )
        row = mine[0]
        if row.get("termination") != "success":
            raise Refused(
                f"{label} did not decode the probe: termination {row.get('termination')!r}; "
                f"{(r.stderr or '').strip()[-300:]}"
            )
        if not isinstance(row.get("hash"), str) or not row["hash"]:
            raise Refused(f"{label}'s probe row has no output hash: {row!r}")
        if not isinstance(row.get("out"), int):
            raise Refused(f"{label}'s probe row has no output size: {row!r}")
        by[label] = row
    return by


def _check_probe(driver: str, new: str, old: str, arm: str, work, *labels: str) -> None:
    with tempfile.TemporaryDirectory(dir=work) as tmp:
        probe, size = _probe_input(Path(tmp))
        rows = _probe_rows(driver, list(labels), probe)
    for label, row in rows.items():
        if row["out"] != size:
            raise Refused(f"{label} decoded {row['out']} bytes of the probe, expected {size}")
    hashes = {row["hash"] for row in rows.values()}
    if len(hashes) != 1:
        raise Refused(
            f"the two builds disagree on the probe's output hash for arm {arm!r}: {sorted(hashes)}"
        )


def plan(new: str, old: str, arm: str, work: Path | None = None) -> tuple[str, str, str, str]:
    for exe in (new, old):
        if not os.access(exe, os.X_OK):
            raise Refused(f"{exe} is not an executable")
    if not _carries(new, MARKER):
        # the newer release itself predates the protocol: its own driver drives its own arm
        # and the older release as an ARM@EXE child, exactly as it did before the protocol
        _check_probe(new, new, old, arm, work, f"{arm}", f"{arm}@{old}")
        return "current", new, f"{arm},{arm}@{old}", "-"
    if not speaks_protocol(new, arm):
        raise Refused(f"the newer harness {new} does not accept arm {arm!r} (ab validate/1)")
    if speaks_protocol(old, arm):
        return "current", new, f"{arm},{arm}@{old}", "-"
    if _carries(old, MARKER):
        raise Refused(
            f"{old} speaks ab validate/1 yet does not accept arm {arm!r}: "
            "a current harness that rejects an arm is not a legacy one"
        )
    _check_probe(old, new, old, arm, work, f"{arm}@{new}", f"{arm}@{old}")
    return "legacy", old, f"{arm}@{new},{arm}@{old}", f"{arm}@{new}"


def relabel(runs: Path, old: str, new: str) -> int:
    """Rename a label in the rows' `arm` field, leaving every other byte as written."""
    out, changed = [], 0
    needle, repl = f'"arm":{json.dumps(old)}', f'"arm":{json.dumps(new)}'
    for line in runs.read_text().splitlines(keepends=True):
        if line.strip():
            try:
                row = json.loads(line)
            except ValueError as e:
                raise Refused(f"{runs}: not JSON lines: {e}") from e
            if isinstance(row, dict) and row.get("arm") == old:
                if needle not in line:
                    raise Refused(f"{runs}: cannot rewrite the arm of {line.strip()[:80]!r}")
                line = line.replace(needle, repl, 1)
                changed += 1
        out.append(line)
    if not changed:
        raise Refused(f"{runs} has no row for arm {old!r}")
    tmp = runs.with_name(runs.name + ".relabel")
    tmp.write_text("".join(out))
    tmp.replace(runs)
    return changed


def main(argv=None) -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("plan")
    a.add_argument("new")
    a.add_argument("old")
    a.add_argument("arm")
    a.add_argument("--work")
    b = sub.add_parser("relabel")
    b.add_argument("runs")
    b.add_argument("old_label")
    b.add_argument("new_label")
    args = p.parse_args(argv)
    try:
        if args.cmd == "plan":
            print(*plan(args.new, args.old, args.arm, Path(args.work) if args.work else None))
        else:
            print(f"relabelled {relabel(Path(args.runs), args.old_label, args.new_label)} rows")
    except Refused as e:
        print(f"legacy_ab: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
