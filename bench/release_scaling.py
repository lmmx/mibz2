#!/usr/bin/env python3
"""Release-scaling runs: `examples/ab.rs` runs made off CI (just bench-release-scaling),
kept with their machine.

    python3 bench/release_scaling.py record DIR --runs RUNS.jsonl [--env ENV.json]
        [--lscpu LSCPU.txt] [--machine NAME] [--ref ARM] [--arm ARM=LABEL ...]
        [--file NAME=PATH ...] [--note TEXT] [--date YYYY-MM-DD]

writes DIR/<date>-<machine>-<release>/ (the reference arm's label; a second such run that
day gets -2, and so on, never overwriting one): the harness's records as they were (runs.jsonl), the
machine as the runs saw it (env.json, from `ab env`), and meta.json: the date, the CPU
model and counts (from --lscpu, an `lscpu` output saved on that machine, else this one's),
the reference arm, each arm's label (a release or commit), each corpus's bytes and
SHA-256 (--file, when the files are at hand), and a note.

The History page's Release scaling view (docs/scripts/bench_release_scaling.py) reads
every such directory. CI's figures never depend on them: a pull request benches without any.
"""

import argparse
import hashlib
import json
import platform
import re
import shutil
import subprocess
import sys
from datetime import date
from pathlib import Path


RELEASE_TAG = re.compile(r"^(?:v|py-)([0-9]+)\.([0-9]+)\.([0-9]+)$")


def release_version(ref: str) -> tuple[int, int, int] | None:
    match = RELEASE_TAG.fullmatch(ref)
    if match is None:
        return None
    return (int(match.group(1)), int(match.group(2)), int(match.group(3)))


def release_label(ref: str) -> str:
    version = release_version(ref)
    return ".".join(map(str, version)) if version else ref


def select_releases(new: str = "", old: str = "") -> tuple[str, str]:
    """Pick published stable versions, including a Python-only partial publication.

    Matching crate/Python aliases are one release. Divergent aliases are ambiguous,
    so automatic selection of that release fails before timing; an unrelated historical
    conflict or an explicitly disambiguated tag does not block other releases. Two
    explicit revisions remain usable for registered comparisons, independently of the
    release inventory.
    """
    if new and old:
        return new, old
    tags = subprocess.run(
        ["git", "tag", "--list", "v*", "py-*"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.splitlines()
    releases: dict[tuple[int, int, int], tuple[str, str]] = {}
    conflicts: set[tuple[int, int, int]] = set()
    for tag in sorted(tags):
        version = release_version(tag)
        if version is None:
            continue
        commit = subprocess.run(
            ["git", "rev-parse", "--verify", f"refs/tags/{tag}^{{commit}}"],
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
        if version in releases and releases[version][1] != commit:
            conflicts.add(version)
            continue
        # Prefer the conventional crate tag when both aliases agree.
        if version not in releases or tag.startswith("v"):
            releases[version] = tag, commit
    if not new:
        if not releases:
            raise ValueError("no stable vX.Y.Z or py-X.Y.Z release tags")
        latest = max(releases)
        if latest in conflicts:
            raise ValueError(
                f"release {'.'.join(map(str, latest))} has conflicting v/py tag commits"
            )
        new = releases[latest][0]
    if not old:
        version = release_version(new)
        earlier = [v for v in releases if version is not None and v < version]
        if not earlier:
            raise ValueError(f"no release before {new}; provide both revisions explicitly")
        prev = max(earlier)
        if prev in conflicts:
            raise ValueError(f"release {'.'.join(map(str, prev))} has conflicting v/py tag commits")
        old = releases[prev][0]
    return new, old


def lscpu_fields(text: str) -> dict:
    """`lscpu`'s 'Key: value' lines, as a dict."""
    out = {}
    for line in text.splitlines():
        if ":" in line:
            key, _, value = line.partition(":")
            out[key.strip()] = value.strip()
    return out


def machine(lscpu: Path | None) -> dict:
    """The CPU model, its sockets, cores and threads, and the OS."""
    if lscpu is not None:
        text = lscpu.read_text()
    else:
        try:
            text = subprocess.run(["lscpu"], capture_output=True, text=True, check=True).stdout
        except (OSError, subprocess.CalledProcessError):
            text = ""
    f = lscpu_fields(text)
    num = lambda k: int(f[k]) if f.get(k, "").isdigit() else None  # noqa: E731
    sockets, per_socket, per_core = (
        num("Socket(s)"),
        num("Core(s) per socket"),
        num("Thread(s) per core"),
    )
    return {
        "cpu": f.get("Model name"),
        "cpus": num("CPU(s)"),
        "cores": sockets * per_socket if sockets and per_socket else None,
        "threads_per_core": per_core,
        "max_mhz": f.get("CPU max MHz"),
        "os": None if lscpu is not None else f"{platform.system()} {platform.release()}",
    }


def slug(text: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-") or "machine"


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def record(a: argparse.Namespace) -> None:
    runs = [json.loads(line) for line in a.runs.read_text().splitlines() if line.strip()]
    if not runs:
        sys.exit(f"{a.runs}: no runs")
    arms = sorted({r["arm"] for r in runs})
    ref = a.ref or arms[0]
    if ref not in arms:
        sys.exit(f"--ref {ref}: not an arm of these runs ({', '.join(arms)})")
    labels = dict(x.split("=", 1) for x in a.arm)
    files = {}
    for spec in a.file:
        name, _, path = spec.partition("=")
        p = Path(path)
        files[name] = {"bytes": p.stat().st_size, "sha256": sha256(p)}
    m = machine(a.lscpu)
    day = a.date or date.today().isoformat()
    # (the reference arm's release in the name too, so two releases recorded the same day on
    # the same machine keep a directory each)
    release = re.sub(r"[^a-z0-9.]+", "-", labels.get(ref, ref).lower()).strip("-.")
    out = a.dir / f"{day}-{slug(a.machine or m['cpu'] or 'machine')}-{release}"
    # (and a second run of the same pair that day beside the first, never over it)
    n = 1
    while out.exists():
        n += 1
        out = out.with_name(f"{day}-{slug(a.machine or m['cpu'] or 'machine')}-{release}-{n}")
    out.mkdir(parents=True)
    shutil.copyfile(a.runs, out / "runs.jsonl")
    if a.env:
        shutil.copyfile(a.env, out / "env.json")
    meta = {
        "date": day,
        "machine": a.machine,
        **m,
        "ref": ref,
        "arms": {arm: labels.get(arm, arm) for arm in arms},
        "files": files,
        "rounds": len({r["round"] for r in runs}),
        "threads": sorted({r["threads"] for r in runs}),
        "note": a.note,
    }
    (out / "meta.json").write_text(json.dumps(meta, indent=2) + "\n")
    print(out)


def routes(runs: Path) -> list[str]:
    """Which route each (corpus, threads, arm) cell took, from the threads `ab` observed per run.

    The pool names its workers `mibz2-N` beside `mibz2-scan`; direct contiguous placement (0.5.31,
    chosen only on the unrestricted i9 cell) spawns unnamed scoped workers. So a cell whose runs
    all show `mibz2-scan` took the pool, none the direct route, a mix is reported as such.
    This is inferred from thread names, and the report says so."""
    cells: dict[tuple, list[bool]] = {}
    for line in runs.read_text().splitlines():
        if not line.strip():
            continue
        r = json.loads(line)
        if r.get("termination") not in (None, "success"):
            continue
        key = (
            r.get("corpus"),
            r.get("threads"),
            str(r.get("arm", "")).split("@")[0],
            "@" in str(r.get("arm", "")),
        )
        cells.setdefault(key, []).append("mibz2-scan" in str(r.get("observed_threads", "")).split())
    out = [
        "route per cell (inferred from the observed thread names: pool = mibz2-N workers and mibz2-scan; direct = neither)"
    ]
    for (corpus, threads, arm, other), seen in sorted(
        cells.items(), key=lambda kv: (str(kv[0][0]), kv[0][1] or 0, kv[0][3])
    ):
        route = (
            "pool"
            if all(seen)
            else "direct"
            if not any(seen)
            else f"mixed ({sum(seen)}/{len(seen)} pool)"
        )
        out.append(
            f"{corpus} {threads}T {'older release' if other else 'newer release'} ({arm}): {route}, {len(seen)} run(s)"
        )
    return out


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    select = sub.add_parser("select", help="select NEW/OLD stable release tags")
    select.add_argument("--new", default="")
    select.add_argument("--old", default="")
    rt = sub.add_parser("route", help="which route each cell of a runs.jsonl took")
    rt.add_argument("runs", type=Path)
    r = sub.add_parser("record")
    r.add_argument("dir", type=Path)
    r.add_argument("--runs", type=Path, required=True)
    r.add_argument("--env", type=Path)
    r.add_argument("--lscpu", type=Path)
    r.add_argument("--machine")
    r.add_argument("--ref")
    r.add_argument("--arm", action="append", default=[], help="ARM=LABEL, e.g. mibz2=0.2.4")
    r.add_argument("--file", action="append", default=[], help="NAME=PATH, a corpus file")
    r.add_argument("--note")
    r.add_argument("--date")
    a = ap.parse_args()
    if a.cmd == "route":
        print("\n".join(routes(a.runs)))
    elif a.cmd == "record":
        record(a)
    elif a.cmd == "select":
        try:
            new, old = select_releases(a.new, a.old)
        except (ValueError, subprocess.CalledProcessError) as exc:
            sys.exit(f"bench-release-scaling: {exc}")
        print("\t".join((new, old, release_label(new), release_label(old))))


if __name__ == "__main__":
    main()
