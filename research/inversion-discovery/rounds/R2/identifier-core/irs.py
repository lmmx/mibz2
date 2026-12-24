"""identifier-core R2: runs touched by the identifier set I (literal visits in literal streaks >= 32) and by K = p1AA_id;
per-block distributions of K stitches and K-table size (usage: irs.py OUT.json; reads out_all233.jsonl)"""
import sys, json
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np
A = np.zeros(256, bool)
for ch in b"0123456789abcdefABCDEF$-": A[ch] = True
def runs_of_true(v):
    d = np.diff(np.concatenate(([0], v.astype(np.int8), [0]))); s = np.flatnonzero(d == 1); e = np.flatnonzero(d == -1)
    return s, e - s
tot = dict(I=0, I_runs=0, I_w1_rows=0, K=0, K_runs=0, I_bytes_lit=0, I_in_K=0, I_succ_in_K=0)
for i in B.ids():
    b = B.load(i); n, p = b.n, b.p
    st, ln, by = b.runs(); w = np.repeat(ln, ln)
    R = b.open_retained(); cnt = np.bincount(b.L, minlength=256); F = np.repeat(np.arange(256, dtype=np.uint8), cnt)
    notp = np.ones(n, bool); notp[p] = False
    K = R & (w <= 16) & A[F] & A[b.L] & notp
    tr, tt, tl = b.tour(R); m = len(tr)
    s, l = runs_of_true(tl == 1); Iv = np.zeros(m, bool)
    for a, c in zip(s[l >= 32], l[l >= 32]): Iv[a:a + c] = True
    rid = np.searchsorted(st, tr[Iv], side="right") - 1
    tot["I"] += int(Iv.sum()); tot["I_runs"] += len(np.unique(rid)); tot["I_w1_rows"] += int((w[tr[Iv]] == 1).sum())
    kv = K[tr]; tot["I_in_K"] += int((Iv & kv).sum()); tot["I_succ_in_K"] += int((Iv & np.roll(kv, -1)).sum())
    tot["K"] += int(kv.sum()); tot["K_runs"] += len(np.unique(np.searchsorted(st, np.flatnonzero(K), side="right") - 1))
rows = [json.loads(x) for x in open("out_all233.jsonl")]
s = np.array([r["p1AA_id"]["stretches"] for r in rows]); kb = np.array([r["p1AA_id"]["K"] * 4 / 1024 for r in rows])
q = lambda a: [float(np.percentile(a, x)) for x in (0, 10, 50, 90, 100)]
tot["K_stitch_pairs_per_block_p0_10_50_90_100"] = q(s); tot["K_table_4B_KiB_p0_10_50_90_100"] = q(kb)
tot["K_table_3B_KiB_p0_10_50_90_100"] = q(kb * 0.75)
tot["I_runs_per_visit"] = tot["I_runs"] / tot["I"]; tot["I_w1_share"] = tot["I_w1_rows"] / tot["I"]
json.dump(tot, open(sys.argv[1], "w"), indent=1); print(json.dumps(tot, indent=1))
