"""Check the covering bound P_1(pi_R in R-order) >= runs(L_R) - pieces(tau) on 23 blocks, where
pi_R = Q o tau (map/open-structure s1.6, s2), Q = Psi_{L_R} has runs(L_R) pieces (I -> D), tau has the
maximal-band count of pieces (D -> I). Pointwise law (TwinChain.lean `break_comp`): a non-break of g at i
followed by a non-break of f at g(i) is a non-break of f o g at i; so breaks(Q) <= breaks(Q o tau) + breaks(tau^-1)
and P_1 >= runs(L_R) - bands. ANALYSIS ONLY."""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

S23 = [47, 120, 194, 85, 5, 41, 359, 367, 305, 321, 399, 387, 1, 34, 69, 110, 148, 184, 218, 255, 291, 332, 369]
tot = dict(m=0, runsLR=0, P1=0, maxbands=0)
for i in S23:
    b = B.load(i)
    mask = b.open_retained()
    R = np.flatnonzero(mask)
    m = len(R)
    LR = b.L[R]
    runsLR = int(1 + (LR[1:] != LR[:-1]).sum())
    r = [json.loads(l) for l in open("out_s12.jsonl")] + [json.loads(l) for l in open("out_os12.jsonl")]
    rr = {x["id"]: x for x in r}[i]
    P1, mb = rr["cuts_P1"], rr["maximal_bands"]
    assert P1 >= runsLR - mb, (i, P1, runsLR, mb)
    for k, v in (("m", m), ("runsLR", runsLR), ("P1", P1), ("maxbands", mb)):
        tot[k] += v
print(tot, f"bound runs(L_R)-bands = {tot['runsLR']-tot['maxbands']:,} <= P_1 = {tot['P1']:,}; "
      f"runs(L_R)/m = {tot['runsLR']/tot['m']:.4f}, P_1/m = {tot['P1']/tot['m']:.4f}, bands/m = {tot['maxbands']/tot['m']:.4f}")
