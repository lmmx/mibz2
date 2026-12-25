#!/usr/bin/env python3
"""run.py OUT BUILDDIR CORPORA PLAN BUILD WORKERS FIRST:END SETTLE [CELL...]: one process at a time.

Rounds FIRST to END - 1. Arms are paired by round: each round runs a cell's arms back to back, in `order(arms, round)`.
Appends one JSON line a process: the probe's line plus the process's wall (spawn to exit), its CPU,
and the CPUs other processes used meanwhile.
"""

import json
import os
import subprocess
import sys
import time
from pathlib import Path

# arm -> (binary, the probe's arm)
ARMS = {
    "0.5.35": ("base", "api"),
    "api": ("proto", "api"),
    "into": ("proto", "into"),
    "bare": ("proto", "bare"),
    "once": ("proto", "once"),
    "plain": ("plain", "into"),
}
SEQ = ["b250", "d286", "a393", "f523", "e567", "c651"]
MIXED = ["a393", "b250", "c651", "d286", "e567", "f523"]
GUARDS = {
    "text-x8": "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2",
    "text": "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
    "random": "research/pooled-division/corpora/random.bz2",
}
WIKI = ["wikidata-x4", "wikidata-distinct-1200"]
ORDERS = {"smallest first": SEQ, "largest first": SEQ[::-1], "mixed": MIXED}


def plan(name: str, c: Path) -> dict:
    """cell -> (arms, laps, files, threads or None for WORKERS)"""
    every = list(ARMS)
    one, seq, small = {"i9": (6, 2, 6), "smoke": (2, 2, 2), "vm": (6, 2, 8)}[name]
    cells = {k: (every, one, [c / f"{k}.bz2"]) for k in WIKI}
    cells |= {
        k: (["0.5.35", "api", "into", "bare", "plain"], seq, [c / "seq" / f"{n}.bz2" for n in v])
        for k, v in ORDERS.items()
    }
    cells["small-32"] = (every, one, sorted((c / "small").glob("*.bz2")))
    cells |= {k: (every, small, [Path(v)]) for k, v in GUARDS.items()}
    # fewer than eight threads take the general route, on the i9 as on every machine without the
    # direct one. There `plain` is what a system without `mremap` runs, except that it has glibc's
    # allocator and so `settle`
    few = ["0.5.35", "into", "plain"]
    cells["x4, 4 threads"] = (few, one, [c / "wikidata-x4.bz2"], 4)
    cells["mixed, 4 threads"] = (few, seq, [c / "seq" / f"{n}.bz2" for n in MIXED], 4)
    cells["text, 4 threads"] = (few, small, [Path(GUARDS["text"])], 4)
    return {k: v if len(v) == 4 else (*v, None) for k, v in cells.items()}


def order(arms: list[str], r: int) -> list[str]:
    """Round pairs: a rotation, then the same one reversed. Over any even number of rounds every arm
    runs before every other exactly half the time, whatever the number of arms.
    """
    k = r // 2 % len(arms)
    turned = arms[k:] + arms[:k]
    return turned[::-1] if r % 2 else turned


def busy() -> float:
    v = [int(x) for x in Path("/proc/stat").read_text().split("\n")[0].split()[1:9]]
    return (sum(v) - v[3] - v[4]) / os.sysconf("SC_CLK_TCK")


def main() -> None:
    out, bins, c = (Path(a) for a in sys.argv[1:4])
    name, build = sys.argv[4:6]
    workers, settle = int(sys.argv[6]), float(sys.argv[8])
    begin, end = (int(x) for x in sys.argv[7].split(":"))
    cells = plan(name, c)
    if sys.argv[9:]:
        cells = {k: cells[k] for k in sys.argv[9:]}
    suffix = "-jcc32-bin" if build == "jcc32" else "-bin"
    names = list(cells)
    with out.open("a") as f:
        for r in range(begin, end):
            for cell in names[r % len(names) :] + names[: r % len(names)]:
                arms, laps, files, threads = cells[cell]
                if build == "jcc32":
                    arms = [a for a in arms if a != "plain"]
                for arm in order(arms, r):
                    time.sleep(settle)
                    exe, mode = ARMS[arm]
                    env = dict(os.environ)
                    if threads and "WOP_ROUTE" in env:
                        env["WOP_ROUTE"] = "general"  # (the VM's dry run)
                    b, t = busy(), time.monotonic()
                    p = subprocess.Popen(
                        [bins / f"{exe}{suffix}", mode, str(threads or workers), str(laps), *files],
                        stdout=subprocess.PIPE,
                        env=env,
                    )
                    text = p.stdout.read()
                    _, code, u = os.wait4(p.pid, 0)
                    p.returncode = os.waitstatus_to_exitcode(code)
                    wall, cpu = time.monotonic() - t, u.ru_utime + u.ru_stime
                    if p.returncode:
                        sys.exit(f"{cell} {arm}: exit {p.returncode}")
                    row = json.loads(text) | {
                        "arm": arm,
                        "round": r,
                        "build": build,
                        "cell": cell,
                        "files": [Path(x).stem for x in files],
                        "wall_ms": round(wall * 1e3, 2),
                        "cpu_ms": round(cpu * 1e3, 1),
                        "others_busy": round(max(0.0, (busy() - b - cpu) / wall), 3),
                    }
                    f.write(json.dumps(row) + "\n")
                    f.flush()


if __name__ == "__main__":
    main()
