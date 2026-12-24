#!/usr/bin/env python3
"""cps_push_kmin.py: PL push jump links with a minimum run length K before a push (fewer, longer copies),
in the shipped twelve-lane order; pooled x1 and dev skip, taken copies and copied visits for K = 2, 3, 4, 6, 8, 12, 16.
Usage (from /home/user/mibz2): python3 research/explorations/paid-inversion-climb/synth/C/scripts/cps_push_kmin.py
"""
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve()
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parents[3] / "captures"))
from load import blocks, load  # noqa: E402
import cps_push_sim as P  # noqa: E402

KS = (2, 3, 4, 6, 8, 12, 16)


def main():
    tot = {(t, k): defaultdict(int) for t in ("x1", "dev") for k in KS}
    for b in blocks():
        B = load(b)
        m, tour, succ, code, wlen, root = P.block_links(B)
        for K in KS:
            st = P.simulate(m, tour, succ, code, wlen, int(root), P.VARIANTS["PL"], kmin=K)
            T = tot[(b[0], K)]
            for key in ("skipped", "taken", "taken_k", "m", "pushes", "src_before", "src_before_k"):
                T[key] += st[key]
            T["exact"] += int(st["exact"])
        print(f"{b[0]}-b{b[1]} done", flush=True)
    for (tag, K), T in tot.items():
        m = T["m"]
        print(f"POOLED {tag} PL K>={K}: skipped {T['skipped'] / m:.4f} m, taken {T['taken'] / m:.5f} m "
              f"(mean k {T['taken_k'] / max(1, T['taken']):.2f}), copied visits {T['taken_k'] / m:.4f} m, "
              f"pushes {T['pushes'] / m:.5f} m, src-before visits {T['src_before_k'] / m:.4f} m, exact {T['exact']}/8")


if __name__ == "__main__":
    main()
