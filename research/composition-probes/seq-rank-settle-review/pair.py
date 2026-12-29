"""Paired review timing. Fresh process per call, pinned to CPU 2, order balanced over three arms.

python3 pair.py SCORE_DIR GROUPS B=EXE:MODE X=EXE:MODE C=EXE:MODE FILE...
Each EXE is a built `seqprobe`; SCORE_DIR holds #4012's score.py, whose bootstrap this reuses.
"""

import os
import subprocess
import sys
from pathlib import Path
from statistics import median

sys.path.insert(0, sys.argv[1])
from score import interval  # noqa: E402

ORDERS = ("BXCCXB", "XCBBCX", "CBXXBC")


def call(arm, file):
    """One whole read through EOF: nanoseconds and peak KiB."""
    exe, mode = arm.rsplit(":", 1)
    exe = str(Path(exe).resolve())
    with subprocess.Popen([exe, file, "read", "0", mode], stdout=subprocess.PIPE) as p:
        ns = int(p.stdout.read().split(b"\t")[4])
        _, status, usage = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError((exe, p.returncode))
    return ns, usage.ru_maxrss


def main():
    """Print each arm's paired ratio to B, with its 95% interval and peak."""
    os.sched_setaffinity(0, {2})
    groups = int(sys.argv[2])
    arms = dict(a.split("=", 1) for a in sys.argv[3:6])
    for file in sys.argv[6:]:
        times, peaks = [], []
        for i in range(groups):
            t, r = dict.fromkeys("BXC", 0), {}
            for a in ORDERS[i % 3]:
                ns, r[a] = call(arms[a], file)
                t[a] += ns
            times.append(t)
            peaks.append(r)
        print(
            f"{Path(file).stem} n={groups} B {median(t['B'] for t in times) / 2e6:.1f} ms", end=""
        )
        for a in "XC":
            m, lo, hi = interval([t[a] / t["B"] for t in times])
            rss = median(r[a] / r["B"] for r in peaks)
            print(f"  {a} {m:.4f} [{lo:.4f}, {hi:.4f}] rss {rss:.3f}", end="")
        print(flush=True)


main()
