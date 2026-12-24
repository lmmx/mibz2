import sys
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools"); sys.path.insert(0, ".")
import numpy as np, blocks as B, openmirror as OM, v5d
b = B.load(1); o = OM.build(b.L, b.p, 16)
used, cnt, aux = v5d.a1_parse(b, o["R"], 64)
isa = aux["isa"]; T = b.T.tobytes(); n = b.n; D = o["D"]
# monkeypatch: rerun mechanism but keep copy_at/dicts by copying code path
import types
src = open("v5d.py").read()
C = v5d.run_mechanism(b, o, used, isa)
print({k: C[k] for k in ("out_ok", "out_len", "entries", "copies")})
# independent: expected entries from oracle
exp = {}
for gi, g in enumerate(used):
    l = g["l"]
    for j, mm in enumerate(g["mem"]):
        s, f = mm["s"], mm["f"]
        yf = int(D[isa[s + f]])
        exp[yf] = (gi, j, s, f, l)
# walk Open's tour in time order: check each y_first is a visit at time s+f
R = o["R"]
rt = np.flatnonzero(R[isa])
print("first visits are visits:", all(R[isa[s+f]] for (gi,j,s,f,l) in exp.values()))
# check where s+f falls and whether the leader word at level f begins at s0+f
cnt_bad = 0
for yf, (gi, j, s, f, l) in exp.items():
    g = used[gi]; s0 = g["mem"][0]["s"]; f0 = g["mem"][0]["f"]
    # is s0+f a visit time of the leader? (dictionary offset assumes contiguous bytes from s0+f0)
    pass
