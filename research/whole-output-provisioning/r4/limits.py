#!/usr/bin/env python3
"""limits.py BUILDDIR EXPECTED FILE...: decodes under a hard memory limit, v0.5.35 against the prototype.

For RLIMIT_AS (all address space) and RLIMIT_DATA (private writable memory), on both routes, finds by
bisection the smallest limit, to 8 MiB, under which each arm decodes the files in turn, twice over. Every
run must end in one of two ways: the right bytes, or an abort (SIGABRT, or a panic's exit 101) that
says memory was refused. A crash or a wrong byte fails the script. Untimed, so runs share the machine.
"""

import json
import os
import resource
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

STEP = 8 << 20
ARMS = {
    "0.5.35": ("base", "api"),
    "api": ("proto", "api"),
    "into": ("proto", "into"),
    "plain": ("plain", "into"),
}


def attempt(
    bins: Path, arm: str, route: str, kind: int, limit: int, files: list, want: dict
) -> bool:
    exe, mode = ARMS[arm]
    p = subprocess.run(
        [bins / f"{exe}-bin", mode, "10", "2", *files],
        env=os.environ | {"WOP_ROUTE": route},
        preexec_fn=lambda: resource.setrlimit(kind, (limit, limit)),
        capture_output=True,
        text=True,
    )
    if p.returncode == 0:
        for c in json.loads(p.stdout)["calls"]:
            name = Path(files[c["file"]]).stem
            if [c["out"], c["hash"]] != want[name]:
                sys.exit(f"{arm} {route} at {limit}: wrong bytes for {name}")
        return True
    if p.returncode not in (-6, 101) or not any(
        s in p.stderr
        for s in (
            "memory allocation of",
            "Cannot allocate",
            "WouldBlock",
            "OutOfMemory",
            "failed to spawn",
        )
    ):
        sys.exit(f"{arm} {route} at {limit >> 20} MiB: exit {p.returncode}: {p.stderr[-400:]}")
    return False


def least(job: tuple) -> tuple:
    bins, arm, route, name, kind, files, want = job
    lo, hi = 0, 8 << 30
    if not attempt(bins, arm, route, kind, hi, files, want):
        sys.exit(f"{arm} {route}: refused at 8 GiB")
    tries = 1
    while hi - lo > STEP:
        mid = (lo + hi) // 2
        tries += 1
        if attempt(bins, arm, route, kind, mid, files, want):
            hi = mid
        else:
            lo = mid
    return route, name, arm, hi >> 20, tries


def main() -> None:
    bins, want, files = Path(sys.argv[1]), json.loads(Path(sys.argv[2]).read_text()), sys.argv[3:]
    kinds = {"RLIMIT_AS": resource.RLIMIT_AS, "RLIMIT_DATA": resource.RLIMIT_DATA}
    jobs = [
        (bins, arm, route, name, kind, files, want)
        for route in ("direct", "general")
        for name, kind in kinds.items()
        for arm in ARMS
    ]
    with ThreadPoolExecutor(3) as pool:
        rows = list(pool.map(least, jobs))
    print("| route | limit | " + " | ".join(ARMS) + " |\n|---|---|" + "--:|" * len(ARMS))
    for route in ("direct", "general"):
        for name in kinds:
            print(
                f"| {route} | {name} | "
                + " | ".join(str(m) for r, n, _, m, _ in rows if (r, n) == (route, name))
                + " |"
            )
    print(f"\nMiB. {sum(r[4] for r in rows)} runs: each the right bytes or a clean refusal.")


if __name__ == "__main__":
    main()
