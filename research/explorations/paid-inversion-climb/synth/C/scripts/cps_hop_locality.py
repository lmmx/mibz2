#!/usr/bin/env python3
"""cps_hop_locality.py: are the hops a pushed jump removes cheap hops? (b-seed-sys-copy-phrase-spell, C/b)

Replays the shipped twelve-lane, 96-anchor chase order with no jumps (cps_push_sim.simulate with no
probes), records the line (row >> 4, 16 links of 4 B) of every link read, and computes each read's LRU
reuse distance in distinct lines (Fenwick tree over access times). A read whose distance is < 512 lines
(32 KiB) is taken as an L1 hit, < 4,096 (256 KiB) an L2 hit, else L3 or DRAM (fully associative LRU, no
prefetch: the same model as map/theory-data.md 3.9). Then it runs the PL push (in-line probes) and reports
the class mix of the reads the jumps remove. Prices per class use the atlas MLP ratios
(rand_hop_mlp_open_l1 0.67, _l2 1.33, _l3 4.45 ns) rescaled so that the baseline mix averages the corrected
1.10 ns a hop (29.2 ms x1 / m); a removed read is credited its class price.

Usage (from /home/user/mibz2): python3 research/explorations/paid-inversion-climb/synth/C/scripts/cps_hop_locality.py [K ...]
(K = minimum pushed run length, default 2; the witness run used 2 4 8 16)
"""
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve()
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parents[3] / "captures"))
from load import blocks, load  # noqa: E402
import cps_push_sim as P  # noqa: E402

L1_LINES, L2_LINES = 512, 4096
PRICE = {"L1": 0.67, "L2": 1.33, "L3": 4.45}
HOP_NS = 29.2 / 26_567_581 * 1e6


def access_order(m, tour, succ, code, wlen, root):
    """Rows read by the baseline chase, in issue order (lane-interleaved), from the no-probe replay."""
    at = [(root + i * m // P.N_ANCH) % m for i in range(P.N_ANCH)]
    anchor = set(at)
    succ_l = succ.tolist()
    owner = list(range(P.LANES))
    cur = [at[k] for k in range(P.LANES)]
    first = [True] * P.LANES
    done = [False] * P.LANES
    nxt, complete, seq = P.LANES, 0, []
    while complete < P.N_ANCH:
        for _ in range(P.QUANTUM):
            for lane in range(P.LANES):
                if owner[lane] is None or done[lane]:
                    continue
                x = cur[lane]
                if not first[lane] and x in anchor:
                    done[lane] = True
                    continue
                first[lane] = False
                seq.append(x)
                cur[lane] = succ_l[x]
        for lane in range(P.LANES):
            if owner[lane] is None:
                continue
            if done[lane]:
                complete += 1
                done[lane] = False
                first[lane] = True
                if nxt < P.N_ANCH:
                    owner[lane], cur[lane] = nxt, at[nxt]
                    nxt += 1
                else:
                    owner[lane] = None
    return seq


def reuse_classes(seq):
    T = len(seq)
    bit = [0] * (T + 1)

    def add(i, v):
        i += 1
        while i <= T:
            bit[i] += v
            i += i & -i

    def pref(i):  # sum over [0, i)
        s = 0
        while i > 0:
            s += bit[i]
            i -= i & -i
        return s

    last = {}
    cls = {}
    for t, x in enumerate(seq):
        ln = x >> 4
        lt = last.get(ln)
        if lt is None:
            c = "L3"
        else:
            d = pref(t) - pref(lt + 1)
            c = "L1" if d < L1_LINES else ("L2" if d < L2_LINES else "L3")
            add(lt, -1)
        add(t, 1)
        last[ln] = t
        cls[x] = c
    return cls


def main():
    ks = [int(a) for a in sys.argv[1:]] or [2]
    tot = {(t, K): defaultdict(int) for t in ("x1", "dev") for K in ks}
    for b in blocks():
        B = load(b)
        m, tour, succ, code, wlen, root = P.block_links(B)
        seq = access_order(m, tour, succ, code, wlen, int(root))
        assert len(seq) == m
        cls = reuse_classes(seq)
        base = defaultdict(int)
        for x in seq:
            base[cls[x]] += 1
        line = f"{b[0]}-b{b[1]} m {m}: baseline L1/L2/L3 {base['L1'] / m:.3f}/{base['L2'] / m:.3f}/{base['L3'] / m:.3f}"
        for K in ks:
            st = P.simulate(m, tour, succ, code, wlen, int(root), P.VARIANTS["PL"], kmin=K)
            assert st["exact"]
            rem = defaultdict(int)
            for x in st["skipped_rows"]:
                rem[cls[x]] += 1
            T = tot[(b[0], K)]
            for c in ("L1", "L2", "L3"):
                T["base_" + c] += base[c]
                T["rem_" + c] += rem[c]
            T["m"] += m
            T["taken"] += st["taken"]
            line += (f" | K>={K} removed {len(st['skipped_rows'])} L1/L2/L3 "
                     + "/".join(f"{rem[c] / max(1, len(st['skipped_rows'])):.3f}" for c in ("L1", "L2", "L3")))
        print(line, flush=True)
    for (tag, K), T in tot.items():
        m = T["m"]
        mix = {c: T["base_" + c] / m for c in ("L1", "L2", "L3")}
        raw = sum(mix[c] * PRICE[c] for c in mix)
        scale = HOP_NS / raw
        nrem = sum(T["rem_" + c] for c in mix)
        credit = sum(T["rem_" + c] * PRICE[c] * scale for c in mix)
        print(f"POOLED {tag} PL K>={K}: baseline mix " + " ".join(f"{c} {mix[c]:.4f}" for c in mix)
              + f"; class prices (scaled x{scale:.3f}) " + " ".join(f"{c} {PRICE[c] * scale:.3f}" for c in mix)
              + f" ns; removed reads {nrem} ({nrem / m:.4f} m) mix "
              + " ".join(f"{c} {T['rem_' + c] / max(1, nrem):.4f}" for c in mix)
              + f"; credit {credit / max(1, nrem):.3f} ns a removed read = {credit / m * 26_567_581 / 1e6:.2f} ms x1 "
              f"(at the flat {HOP_NS:.3f} ns: {nrem / m * 26_567_581 * HOP_NS / 1e6:.2f}); taken copies {T['taken'] / m:.5f} m")


if __name__ == "__main__":
    main()
