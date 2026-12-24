#!/usr/bin/env python3
"""fclw2_adv_hang.py: run the inventor's own rlc_fclw2.run on one exhaustive small block whose kid forest has a
cycle while the strip forest is acyclic (bin_n4_p0_l1: L = [1, 1, 0, 0], p = 0, LIMIT 1; LF has two cycles).
The R3 stack (strip forest) finds no cycle; the R5b parent-first composition loop then never terminates.
A watchdog stops it after the given seconds and reports where it was.

    python3 fclw2_adv_hang.py [seconds]
"""
import faulthandler
import signal
import sys
from pathlib import Path
from types import SimpleNamespace

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rlc_fclw2 as F2  # noqa: E402  (the inventor's script, unchanged)


def small_B():
    L = np.array([1, 1, 0, 0], np.uint8)
    n = 4
    # strips (from, to, w, byte) by LeanBwt.RankGaps.split at LIMIT 1, p = 0:
    # run (1, 2) at 0 holds p -> row 0 thin, strip [1, 2) byte 1 -> image [3, 4); run (0, 2) at 2 -> image [0, 2)
    strips = np.array([[1, 3, 1, 1], [2, 0, 2, 0]], np.int64)
    thin = np.array([True, False, False, False])
    # walk/pos/text are only read by the exactness check after the forests; give the walk from p = 0
    order = np.argsort(L, kind="stable")
    psi = order
    walk = np.empty(n, np.int64); r = psi[0]
    for k in range(n):
        walk[k] = r; r = psi[r]
    pos = np.empty(n, np.int64); pos[walk] = np.arange(n)
    return SimpleNamespace(L=L, n=n, p=0, strips=strips, thin=thin, walk=walk, pos=pos, text=L[walk])


def main():
    secs = int(sys.argv[1]) if len(sys.argv) > 1 else 10
    B = small_B()
    F2.load = lambda b: B
    import rlc_fclw_local as FL
    FL.load = lambda b: B

    def stop(_sig, frame):
        print(f"WATCHDOG: rlc_fclw2.run still running after {secs} s; innermost frame "
              f"{frame.f_code.co_name} line {frame.f_lineno}")
        loc = frame.f_locals
        if "path" in loc:
            print(f"  len(path) = {len(loc['path'])}, x = {loc.get('x')}, p2 = {list(loc['p2'])}")
        sys.exit(2)

    signal.signal(signal.SIGALRM, stop)
    signal.alarm(secs)
    res = F2.run(("x", 0))
    signal.alarm(0)
    print("terminated:", res)


if __name__ == "__main__":
    faulthandler.enable()
    main()
