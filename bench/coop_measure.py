"""A real decoder comparison as cooperative batches: examples/ab.rs runs, resumable by round.

Contract: bench/cooperative/LIFECYCLE.md section 7. A schema-2 cooperative plan with a
`measure` object registers a paired whole-decoder comparison; bench/cooperative.py calls
`measure_batch` once per batch and `verify_grid` before final evidence. Nothing here scores a
comparison: the samples go to the existing statistical machinery (`ab summary`,
bench/coop_decoder.py's paired ratios) after the grid verifies.

The `measure` object (frozen with the plan; any change is a new experiment):

    ab          the harness binary, relative to the repository root
                (default target/release/examples/ab)
    arms        ab arms in registered order; ARM@EXE runs ARM in another prepared build
    threads     thread counts, ascending as ab runs them
    files       {corpus path: sha256} in registered order; distinct stems (ab records stems)
    builds      optional {path: sha256} pins for prepared executables (ab and ARM@EXE builds);
                an unpinned executable's digest is recorded by batch 0 and must not change
    prepare     the build of the dispatched pin's harness, run in its checkout before every
                batch: ["cargo", "build", "--release", "--example", "ab"] plus optional
                "--locked" and "--features" F. Required when an unpinned executable is under
                target/, so a binary built from another commit is never measured as this pin
    args        extra `ab run` flags from ALLOWED_ARGS (e.g. ["--settle", "0", "--unpinned"])
    settle      optional {"seconds": S, "interval": I}: `ab settle` before each batch's
                warmup, its line recorded; {"require": true} refuses an unsettled machine
    telemetry   true: `ab telemetry-check` must pass before each batch (required telemetry)
    archive_raw true: retain measured ab records beside normalized samples in the batch's
                machine record, including optional diagnostics. Warmups are always discarded.
    regime      {"equal": [dotted machine keys]} that must equal batch 0's in every batch;
                host, kernel, executables and files always must

Each batch runs the plan's `warmups` rounds (discarded, at global rounds from 0 so the
warmups are identical on every resume), then `rounds_per_batch` rounds at global ids
`index * rounds_per_batch ..`, with `ab run --round-start`, so a resumed comparison continues
one long run's rotate-and-reverse arm order. Prepared builds and corpora are keyed by digest
and never substituted: a changed digest refuses the batch.
"""

from __future__ import annotations

import hashlib
import json
import math
import os
import re
from pathlib import Path
import platform
import subprocess
import tempfile

AB = "target/release/examples/ab"
# ab run flags a plan may register (each with its argument count). The grid's own flags
# (--arms, --threads, --rounds, --round-start) are derived from the plan, never passed here.
ALLOWED_ARGS = {
    "--settle": 1,
    "--max-busy": 1,
    "--pin": 1,
    "--spread": 0,
    "--unpinned": 0,
    "--machine-state": 0,
    "--sysfs-state": 0,
    "--hold-cpu": 1,
    "--hold-max-threads": 1,
    "--prespin-ms": 1,
    "--cap": 1,
}
# examples/ab.rs `parallel`: these arms run once a round, at the fewest threads
SINGLE_THREADED = {
    "libbzip2",
    "libbz2-rs",
    "bz2ngrs",
    "bz2ngrs-oneshot",
    "mibz2-oneshot",
    "bz2ng",
}
ALWAYS_EQUAL = ("host", "kernel", "machine", "executables", "files")


class MeasureError(ValueError):
    pass


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def _stem(path):
    """The corpus name ab records: Rust's file_stem (the name less its last extension)."""
    return Path(path).stem


def validate_measure(plan):
    """Errors for a plan's `measure` object; [] when it is admissible."""
    m = plan.get("measure")
    if not isinstance(m, dict):
        return ["measure must be an object"]
    errs = []
    arms = m.get("arms")
    if (
        not isinstance(arms, list)
        or len(arms) < 2
        or not all(isinstance(a, str) and a and "," not in a for a in arms)
        or len(set(arms)) != len(arms)
    ):
        errs.append("measure.arms: at least two distinct arms")
    threads = m.get("threads")
    if (
        not isinstance(threads, list)
        or not threads
        or not all(type(t) is int and 1 <= t <= 1024 for t in threads)
        or len(set(threads)) != len(threads)
    ):
        errs.append("measure.threads: distinct positive integers")
    files = m.get("files")
    if not isinstance(files, dict) or not files:
        errs.append("measure.files: {path: sha256}")
    else:
        if not all(isinstance(d, str) and len(d) == 64 for d in files.values()):
            errs.append("measure.files: every corpus pinned by sha256")
        stems = [_stem(p) for p in files]
        if len(set(stems)) != len(stems):
            errs.append("measure.files: corpus stems must be distinct (ab records stems)")
    builds = m.get("builds", {})
    if not isinstance(builds, dict) or not all(
        isinstance(d, str) and len(d) == 64 for d in builds.values()
    ):
        errs.append("measure.builds: {path: sha256}")
    args = m.get("args", [])
    if not isinstance(args, list) or not all(isinstance(a, str) for a in args):
        errs.append("measure.args: a list of strings")
    else:
        i = 0
        while i < len(args):
            n = ALLOWED_ARGS.get(args[i])
            if n is None:
                errs.append(f"measure.args: {args[i]!r} is not a registrable ab run flag")
                break
            if n and i + n >= len(args):
                errs.append(f"measure.args: {args[i]} needs a value")
                break
            i += 1 + n
    if "archive_raw" in m and type(m["archive_raw"]) is not bool:
        errs.append("measure.archive_raw: a boolean")
    settle = m.get("settle")
    if settle is not None and (
        not isinstance(settle, dict)
        or not isinstance(settle.get("seconds", 120), (int, float))
        or not 0 < settle.get("seconds", 120) <= 600
    ):
        errs.append("measure.settle: {seconds in (0, 600], interval?, require?}")
    regime = m.get("regime", {})
    if not isinstance(regime, dict) or not all(
        isinstance(k, str) and k for k in regime.get("equal", [])
    ):
        errs.append("measure.regime: {equal: [dotted machine keys]}")
    if not isinstance(m.get("ab", AB), str):
        errs.append("measure.ab: a path")
    else:
        prepare = m.get("prepare")
        if prepare is not None and not _prepare_ok(prepare):
            errs.append("measure.prepare: cargo build --release --example ab [--locked] [--features F]")
        unpinned = [
            p for p in _executables(m) if p not in builds and Path(p).parts[:1] == ("target",)
        ] if isinstance(arms, list) and isinstance(builds, dict) else []
        if unpinned and prepare is None:
            errs.append(f"measure.prepare: required to build {', '.join(unpinned)} at the dispatched pin")
    return errs


PREPARE = ["cargo", "build", "--release", "--example", "ab"]


_FEATURES = re.compile(r"^[A-Za-z0-9_][A-Za-z0-9_,/-]*$")


def _prepare_ok(prepare):
    if not isinstance(prepare, list) or prepare[: len(PREPARE)] != PREPARE:
        return False
    rest = prepare[len(PREPARE) :]
    while rest:
        if rest[0] == "--locked":
            rest = rest[1:]
        elif (
            rest[0] == "--features"
            and len(rest) > 1
            and isinstance(rest[1], str)
            and _FEATURES.match(rest[1])
        ):
            rest = rest[2:]
        else:
            return False
    return True


# cargo's target directory may be redirected by the environment or a user config; the build
# is forced into ./target and its artifact must be the measured path
_TARGET_ENV = ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR")


def prepare_batch(plan, timeout=3600):
    """Build the registered harness at the checked-out (dispatched) pin before a batch.

    The build is forced into ./target (`--target-dir target`, redirecting variables removed),
    and cargo's own artifact record for the `ab` example must name `measure.ab`, so a stale
    binary left by another pin can never be measured under this one. Cargo rebuilds nothing
    when the sources are unchanged, so a resumed batch measures the same build; verify_grid
    checks every batch's digest against batch 0's. A failed build raises MeasureError before
    anything is measured.
    """
    m = plan.get("measure") or {}
    prepare = m.get("prepare")
    if prepare is None:
        return
    if not _prepare_ok(prepare):
        raise MeasureError("unregistrable measure.prepare")
    env = {k: v for k, v in os.environ.items() if k not in _TARGET_ENV}
    cmd = list(prepare) + ["--target-dir", "target", "--message-format=json"]
    try:
        out = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, env=env)
    except subprocess.TimeoutExpired:
        raise MeasureError(f"prepare timed out after {timeout} s") from None
    if out.returncode:
        raise MeasureError(f"prepare failed ({out.returncode}): {out.stderr.strip()[-300:]}")
    want = Path(m.get("ab", AB)).resolve()
    built = set()
    for line in out.stdout.splitlines():
        try:
            rec = json.loads(line)
        except ValueError:
            continue
        if (
            isinstance(rec, dict)
            and rec.get("reason") == "compiler-artifact"
            and (rec.get("target") or {}).get("name") == "ab"
            and rec.get("executable")
        ):
            built.add(Path(rec["executable"]).resolve())
    if want not in built:
        names = ", ".join(sorted(map(str, built))) or "none"
        raise MeasureError(f"prepare built {names}, not the measured {want}")


def arm_order(round_, n):
    """examples/ab.rs `arm_order`: rotated a step each round, reversed every other cycle."""
    order = list(range(n))
    if n == 0:
        return order
    k = round_ % n
    order = order[k:] + order[:k]
    if (round_ // n) % 2 == 1:
        order.reverse()
    return order


def _caps(args):
    caps = {}
    for i, a in enumerate(args):
        if a == "--cap":
            for c in args[i + 1].split(","):
                arm, n = c.split("=", 1)
                caps[arm] = int(n)
    return caps


def expected_cells(plan, rounds):
    """The registered (round, file, threads, arm, position) cells of global `rounds`, in ab's
    order: round, then file, then threads, then the round's arm order; a single-threaded arm
    only at the fewest threads, a capped arm only in its first rounds."""
    m = plan["measure"]
    arms, threads, files = m["arms"], m["threads"], list(m["files"])
    fewest = min(threads)
    caps = _caps(m.get("args", []))
    cells = []
    for r in rounds:
        order = arm_order(r, len(arms))
        for f in files:
            for t in threads:
                for pos, i in enumerate(order):
                    arm = arms[i]
                    name = arm.split("@", 1)[0]
                    if (name in SINGLE_THREADED and t != fewest) or (
                        arm in caps and r >= caps[arm]
                    ):
                        continue
                    cells.append((r, f, t, arm, pos))
    return cells


def batch_rounds(plan, index):
    k = plan["rounds_per_batch"]
    return range(index * k, (index + 1) * k)


def _executables(m):
    paths = [m.get("ab", AB)]
    paths += [a.split("@", 1)[1] for a in m["arms"] if "@" in a]
    return list(dict.fromkeys(paths))


def _digests(m):
    """Check every corpus and pinned build against its registered digest; record the rest."""
    files = {}
    for path, want in m["files"].items():
        got = sha256_file(path)
        if got != want:
            raise MeasureError(f"changed corpus {path}: {got} != registered {want}")
        files[path] = got
    exes = {}
    for path in _executables(m):
        got = sha256_file(path)
        want = m.get("builds", {}).get(path)
        if want is not None and got != want:
            raise MeasureError(f"changed build {path}: {got} != registered {want}")
        exes[path] = got
    return files, exes


def _one_json(argv, timeout, what):
    out = subprocess.run(argv, capture_output=True, text=True, timeout=timeout)
    if out.returncode:
        raise MeasureError(f"{what} failed ({out.returncode}): {out.stderr.strip()[-400:]}")
    lines = [line for line in out.stdout.splitlines() if line.strip()]
    try:
        return json.loads(lines[-1]) if lines else None
    except json.JSONDecodeError as exc:
        raise MeasureError(f"{what}: unreadable output") from exc


def _run_ab(ab, out, m, rounds, start, timeout):
    if Path(out).exists():
        raise MeasureError(f"{out} exists: ab run would append to it")
    argv = [ab, "run", str(out), "--arms", ",".join(m["arms"])]
    argv += ["--threads", ",".join(map(str, m["threads"]))]
    argv += ["--rounds", str(rounds), "--round-start", str(start)]
    argv += list(m.get("args", [])) + list(m["files"])
    result = subprocess.run(argv, capture_output=True, text=True, timeout=timeout)
    if result.returncode:
        raise MeasureError(f"ab run failed ({result.returncode}): {result.stderr.strip()[-400:]}")
    with open(out) as f:
        return [json.loads(line) for line in f if line.strip()], argv


# ab's timing spans inside `wall`, recorded where the arm has them (whole-output arms: the file
# read, the public API call's return and the output's verification; streaming arms: the last
# byte), on wall's clock (#3357). Carried through so a scorer can judge at a matched boundary;
# absent spans stay absent, never zero.
SPANS = ("read_s", "api_s", "verify_s", "last_byte_s")


def sample_of(rec, cell):
    r, f, t, arm, pos = cell
    return {
        **{k: rec[k] for k in SPANS if k in rec},
        "round": r,
        "position": pos,
        "arm": arm,
        "threads": t,
        "file": f,
        "wall": rec.get("wall"),
        "cpu": rec.get("cpu"),
        "rss_kb": rec.get("rss_kb"),
        "hash": rec.get("hash"),
        "termination": rec.get("termination"),
        "err": rec.get("err", ""),
    }


def _match(records, cells, m):
    """Pair ab's records with the registered cells, in order; refuse any departure."""
    stems = {_stem(f): f for f in m["files"]}
    if len(records) != len(cells):
        raise MeasureError(f"ab wrote {len(records)} runs; the batch registers {len(cells)}")
    samples = []
    for rec, cell in zip(records, cells):
        r, f, t, arm, _ = cell
        got = (rec.get("round"), stems.get(rec.get("corpus")), rec.get("threads"), rec.get("arm"))
        if got != (r, f, t, arm):
            raise MeasureError(f"ab ran {got}; the registered order needs {(r, f, t, arm)}")
        samples.append(sample_of(rec, cell))
    return samples


def measure_batch(plan, index, remaining_seconds, workdir=None):
    """Run batch `index` of a `measure` plan within `remaining_seconds`; returns
    {samples, machine, warmups, raw, argv}. Raises MeasureError (never retries)."""
    errs = validate_measure(plan)
    if errs:
        raise MeasureError("; ".join(errs))
    if not 0 <= index < plan["batches"]:
        raise MeasureError(f"batch {index} outside the registered {plan['batches']}")
    if not remaining_seconds or remaining_seconds <= 0:
        raise MeasureError("cumulative budget exhausted")
    m = plan["measure"]
    ab = m.get("ab", AB)
    files, exes = _digests(m)
    machine = {
        "host": platform.node(),
        "kernel": platform.release(),
        "machine": platform.machine(),
        "executables": exes,
        "files": files,
        "affinity": sorted(os.sched_getaffinity(0)),
    }
    deadline_left = float(remaining_seconds)
    machine["env"] = _one_json([ab, "env", "--facts"], deadline_left, "ab env --facts")
    if m.get("telemetry"):
        check = subprocess.run(
            [ab, "telemetry-check"], capture_output=True, text=True, timeout=deadline_left
        )
        machine["telemetry_check"] = check.returncode == 0
        if check.returncode:
            raise MeasureError("required telemetry: ab telemetry-check failed")
    settle = m.get("settle")
    if settle is not None:
        argv = [ab, "settle", "--seconds", str(settle.get("seconds", 120))]
        argv += ["--interval", str(settle.get("interval", 1))]
        line = _one_json(argv, deadline_left, "ab settle")
        machine["settle"] = line
        if settle.get("require") and not (line or {}).get("settled"):
            raise MeasureError("registered settle: the machine did not settle")
    # (ab run appends: every batch writes into its own fresh directory, never a reused file)
    if workdir is not None:
        Path(workdir).mkdir(parents=True, exist_ok=True)
    scratch = Path(tempfile.mkdtemp(prefix=f"coop-measure-{index:04d}-", dir=workdir))
    warm, _ = _run_ab(ab, scratch / "warmup.jsonl", m, plan["warmups"], 0, deadline_left)
    rounds = batch_rounds(plan, index)
    raw, argv = _run_ab(ab, scratch / "batch.jsonl", m, len(rounds), rounds.start, deadline_left)
    samples = _match(raw, expected_cells(plan, rounds), m)
    if m.get("archive_raw"):
        # The cooperative and housed drivers publish samples and machine.
        # Retain the original records only on request, under the batch checksum.
        machine["ab_records"] = raw
    return {
        "samples": samples,
        "machine": machine,
        "warmups": len(warm),
        "raw": raw,
        "argv": argv,
    }


def _dig(d, dotted):
    for k in dotted.split("."):
        if not isinstance(d, dict) or k not in d:
            return ("<absent>",)
        d = d[k]
    return d


def verify_grid(plan, batch_records):
    """Raise MeasureError unless the batches are the plan's complete registered grid.

    Every (round, file, threads, arm) cell exactly once, in the registered global order, every
    run a success with no error, one output hash per registered file (every arm, thread count
    and round decoding a file must agree; distinct files rightly differ), every batch's regime
    comparable to batch 0's
    (ALWAYS_EQUAL and the plan's regime.equal), and the effort within the budget. Returns the
    flat sample list in order."""
    errs = validate_measure(plan)
    if errs:
        raise MeasureError("; ".join(errs))
    records = list(batch_records)
    if len(records) != plan["batches"]:
        raise MeasureError(f"incomplete grid: {len(records)} of {plan['batches']} batches")
    keys = list(ALWAYS_EQUAL) + list(plan["measure"].get("regime", {}).get("equal", []))
    base = records[0].get("machine") or {}
    samples, hashes, effort = [], {}, 0.0
    for i, rec in enumerate(records):
        if rec.get("index", i) != i:
            raise MeasureError(f"batch {i} records index {rec.get('index')}")
        machine = rec.get("machine") or {}
        for k in keys:
            if _dig(machine, k) != _dig(base, k):
                raise MeasureError(f"batch {i}: regime {k} differs from batch 0")
        want = expected_cells(plan, batch_rounds(plan, i))
        got = rec.get("samples") or []
        cells = [
            (s.get("round"), s.get("file"), s.get("threads"), s.get("arm"), s.get("position"))
            for s in got
        ]
        if cells != want:
            missing = set(want) - set(cells)
            extra = [c for c in cells if c not in set(want)]
            dup = len(cells) != len(set(cells))
            raise MeasureError(
                f"batch {i}: grid departs from the registered order"
                f" (missing {len(missing)}, foreign {len(extra)}, duplicated {dup})"
            )
        for s in got:
            if s.get("termination", "success") != "success" or s.get("err"):
                raise MeasureError(f"batch {i}: run {s['round']}/{s['arm']} failed")
            for k in ("wall", "cpu"):
                v = s.get(k)
                if not isinstance(v, (int, float)) or not math.isfinite(v) or v <= 0:
                    raise MeasureError(f"batch {i}: invalid {k} in round {s['round']}")
            hashes.setdefault(s.get("file"), set()).add(s.get("hash"))
        e = rec.get("effort_seconds")
        if e is not None:
            if not isinstance(e, (int, float)) or not math.isfinite(e) or e <= 0:
                raise MeasureError(f"batch {i}: invalid effort")
            effort += e
        samples += got
    for path, seen in hashes.items():
        if len(seen) != 1 or None in seen:
            raise MeasureError(f"output hashes differ: {len(seen)} distinct on {path}")
    if effort > plan["budget_seconds"]:
        raise MeasureError("cumulative budget exceeded")
    return samples
