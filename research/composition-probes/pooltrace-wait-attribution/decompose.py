#!/usr/bin/env python3
"""Post-registration (labelled): split the joint within-block model into held-count and folding ms
on the held-out pool8b rounds. Usage: decompose.py TIMELINE_RUN POOL8_HELDOUT_RUN"""
import sys, math, statistics, bisect
sys.path.insert(0, __import__("os").path.dirname(__import__("os").path.abspath(__file__)))
import attribute as at, fold
ref = at.reference(sys.argv[1])
bF, bM = 0.009925539934477805, 0.1493895460096864
for loF, hiF in [(0.008869600014134841, 0.0110416201513638)]: pass
out = {}
for tag, arm, wk, rnd, tlv, wall in at.load(sys.argv[2], "pool8b"):
    blocks = at.worker_blocks(tlv); span = {b["block"]: (b["start"], b["end"]) for b in blocks}
    iv = fold.busy(tlv); starts = [a for a, _ in iv]
    rows = [r for r in at.features(blocks, ref) if r["ref"] >= at.MIN_REF_NS]
    sF = sM = 0
    for r in rows:
        lo, hi = span[r["block"]]; k = max(0, bisect.bisect_left(starts, lo) - 1); s = 0
        while k < len(iv) and iv[k][0] < hi:
            s += max(0, min(iv[k][1], hi) - max(iv[k][0], lo)); k += 1
        M = s / (hi - lo)
        sF += r["cpu"] * (1 - math.exp(-bF * r["F"])); sM += r["cpu"] * (1 - math.exp(-bM * M))
    out.setdefault(arm, []).append((sF / 1e6 / wk, sM / 1e6 / wk, wall * 1e3))
for arm, v in out.items():
    print(arm, "held ms", round(statistics.median(x[0] for x in v), 2), "fold ms", round(statistics.median(x[1] for x in v), 2), "wall", round(statistics.median(x[2] for x in v), 2))
