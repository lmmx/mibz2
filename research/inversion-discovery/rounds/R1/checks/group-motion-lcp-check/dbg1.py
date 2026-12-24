import sys
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools"); sys.path.insert(0, ".")
import numpy as np, blocks as B, openmirror as OM, v5d
b = B.load(1); o = OM.build(b.L, b.p, 16)
used, cnt, aux = v5d.a1_parse(b, o["R"], 64)
isa = aux["isa"]
# check the copy-region claims directly with oracle text positions
T = b.T.tobytes(); n = b.n
bad = 0
for g in used:
    l = g["l"]; mem = g["mem"]; s0 = mem[0]["s"]; f0 = mem[0]["f"]
    for j, mm in enumerate(mem):
        s, f = mm["s"], mm["f"]
        if T[s+f:s+l] != T[s0+f:s0+l]:
            bad += 1
            if bad < 5: print("text mismatch", j, s, f, l, s0)
print("bad", bad, "groups", len(used))
# overlaps among taken occurrences
iv = sorted((mm["s"], mm["s"] + g["l"]) for g in used for mm in g["mem"])
ov = sum(1 for a, c in zip(iv[:-1], iv[1:]) if c[0] < a[1])
print("overlaps", ov)
