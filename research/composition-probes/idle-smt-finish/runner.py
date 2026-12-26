#!/usr/bin/env python3
"""Runs one registered grid. The grid is plan.py's; nothing here chooses a cell.

  runner.py GRID --out counts.jsonl --bins bins.json --corpora DIR [--smoke]

bins.json is {"default/base": path, ...}; `smt` has one binary a build, named "default/smt". --smoke keeps
every cell and arm, cuts the rounds to one and leaves out the pause, on two pretended pairs of CPUs; the
scorer refuses its records.
"""

import argparse
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plan


def text(path):
    try:
        with open(path) as f:
            return f.read()
    except OSError:
        return ""


def machine():
    huge = [x.split()[1] for x in text("/proc/meminfo").splitlines() if x[:14] == "AnonHugePages:"]
    allowed = sorted(os.sched_getaffinity(0))
    cores = {
        text(f"/sys/devices/system/cpu/cpu{c}/topology/thread_siblings_list").strip()
        for c in allowed
    }
    return {
        "thp": text("/sys/kernel/mm/transparent_hugepage/enabled").strip(),
        "anon_huge_kb": int(huge[0]) if huge else None,
        "cpus": len(allowed),
        "cores": sorted(cores),
        "kernel": os.uname().release,
    }


def busy_ticks():
    v = [int(x) for x in text("/proc/stat").split("\n", 1)[0].split()[1:9]]
    return sum(v) - v[3] - v[4]


def settle(seconds):
    """The pause before each run, and how many CPUs other work kept busy in it (recorded, never a filter)"""
    a = busy_ticks()
    time.sleep(seconds)
    return round((busy_ticks() - a) / os.sysconf("SC_CLK_TCK") / seconds, 3) if seconds else None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("grid", choices=plan.GRIDS)
    ap.add_argument("--out", required=True)
    ap.add_argument("--bins", required=True)
    ap.add_argument("--corpora", required=True)
    ap.add_argument("--smoke", action="store_true")
    a = ap.parse_args()
    with open(a.bins) as f:
        bins = json.load(f)
    smt = a.grid == "smt"
    exe = {
        (b, arm): bins.get(f"{b}/{'smt' if smt else arm}")
        for b, arm, _ in plan.verifications(a.grid)
    }
    files = {c: os.path.join(a.corpora, plan.FILES.get(c, c) + ".bz2") for c in plan.CORPORA}
    for b, arm, c in plan.verifications(a.grid):
        for p in (exe[b, arm], files[c]):
            if not p or not os.path.isfile(p):
                sys.exit(f"registered cell {b} {arm} {c} cannot run: {p!r} is missing")

    with open(a.out, "x") as fh:

        def put(rec):
            fh.write(json.dumps(rec) + "\n")
            fh.flush()

        def run(phase, build, arm, corpus, rnd, *more):
            x = exe[build, arm]
            others = settle(0 if a.smoke else plan.SETTLE_S)
            if not a.smoke:
                subprocess.run(
                    [x, "--prespin", str(plan.PRESPIN_MS)], capture_output=True, check=True
                )
            what = [arm] if smt else [str(plan.CORES)]
            if smt and a.smoke:
                more = (*more, "--cores", "2", "--pretend-pairs")
            r = subprocess.run([x, files[corpus], *what, *more], capture_output=True, text=True)
            rec = {"phase": phase, "build": build, "arm": arm, "corpus": corpus, "round": rnd}
            if r.returncode:
                rec |= {"failed": r.stderr.strip()[-400:] or "no message", "exit": r.returncode}
            else:
                rec |= json.loads(r.stdout)
            put(rec | {"others_busy": others})

        put({"phase": "machine", "grid": a.grid, "smoke": a.smoke, **machine()})
        for b, arm, c in plan.verifications(a.grid):
            run("verify", b, arm, c, 0, "--verify")
        cells = plan.GRIDS[a.grid]["cells"]
        n = 1 if a.smoke else plan.GRIDS[a.grid]["rounds"]
        for phase, count in (("warm", 0 if a.smoke else 1), ("time", n)):
            for r in range(count):
                for k, ((b, c), (arms, every)) in enumerate(cells.items()):
                    if r % every == 0:
                        for arm in plan.order(arms, r // every + k):
                            run(phase, b, arm, c, r)


if __name__ == "__main__":
    main()
