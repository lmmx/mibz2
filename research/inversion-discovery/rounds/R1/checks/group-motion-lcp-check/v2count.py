"""independent recount of V2's decisive numbers (phrases per LCP group) with v5d.py's own LPF/greedy/groups."""
import sys, json
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools"); sys.path.insert(0, ".")
import numpy as np, blocks as B, v5d
C = {}
for s in open("/home/user/mibz2/research/inversion-discovery/rounds/R1/group-motion-lcp/c233.jsonl"):
    r = json.loads(s); C[r["id"]] = r
tot = dict(ph=0, g=0, g1=0, cph=0, cg=0, cg1=0)
for i in map(int, sys.argv[1:]):
    b = B.load(i); n = b.n
    isa = b.isa(); lcpl = b.lcp.astype(np.int64).tolist()
    LPF = v5d.lpf_linear_fast(b.sa, b.lcp)
    st, ln, cp = v5d.greedy_parse(LPF)
    sel = np.flatnonzero(cp & (ln >= 64))
    served = {}
    for q in sel.tolist():
        t, l = int(st[q]), int(ln[q]); x = int(isa[t]); a = x
        while lcpl[a] >= l: a -= 1
        served[(a, l)] = served.get((a, l), 0) + 1
    g1 = sum(1 for v in served.values() if v == 1)
    c = C[i]["L64"]
    print(i, "phrases", len(sel), "groups", len(served), "served1", g1, "| candidate", c["phrases"], c["groups"], c["groups_served1"])
    tot["ph"] += len(sel); tot["g"] += len(served); tot["g1"] += g1
    tot["cph"] += c["phrases"]; tot["cg"] += c["groups"]; tot["cg1"] += c["groups_served1"]
print(tot, "served-1 share", round(tot["g1"] / tot["g"], 4), "sharing factor", round(tot["ph"] / tot["g"], 3))
