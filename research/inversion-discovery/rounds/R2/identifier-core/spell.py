"""identifier-core R2: spelling-side counts for (D0) class-free packed literal spelling and (D1) class-fused stretches.

Tour order from the oracle tour (analysis); literal-ness = Open's code < 256 (literal bands), so D0 needs no class.
D0: spelling scans the tour's u16 codes; a block of 16 consecutive literal codes is packed (one 32 B load, compare,
    pack, one 16 B store) instead of 16 inline-slot spells. Greedy from each literal streak's start:
    packable visits = 16 * floor(l / 16) per maximal literal streak l (linear tour order; page seams ignored).
D1: the identifier-core path writes the literal byte of every visit in K & literal (K = p1AA_id) into a byte buffer
    during the chase and emits ONE stretch code per maximal run of consecutive (K & literal) visits; spelling copies
    the stretch. Counts: stretches by length class, visits, bytes.
usage: spell.py IDS|s12|all OUT.jsonl
"""
import sys, json, time
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np

S12 = [47, 120, 194, 85, 5, 41, 359, 367, 305, 321, 399, 387]
arg = sys.argv[1]
ids = S12 if arg == "s12" else (B.ids() if arg == "all" else [int(x) for x in arg.split(",")])
A = np.zeros(256, bool)
for ch in b"0123456789abcdefABCDEF$-": A[ch] = True
EDGES = [1, 2, 4, 8, 11, 16, 24, 32, 64, 128, 1 << 30]

def runs_of_true(v):
    d = np.diff(np.concatenate(([0], v.astype(np.int8), [0])))
    s = np.flatnonzero(d == 1); e = np.flatnonzero(d == -1)
    return s, e - s

def hist(l):
    """count and visits of runs with length in [EDGES[k], EDGES[k+1])"""
    c = []; v = []
    for a, b_ in zip(EDGES[:-1], EDGES[1:]):
        sel = (l >= a) & (l < b_); c.append(int(sel.sum())); v.append(int(l[sel].sum()))
    return c, v

rows = []
t0 = time.time()
for i in ids:
    b = B.load(i); n, p = b.n, b.p
    st, ln, by = b.runs(); w = np.repeat(ln, ln)
    R = b.open_retained(); m = int(R.sum())
    cnt = np.bincount(b.L, minlength=256); F = np.repeat(np.arange(256, dtype=np.uint8), cnt)
    notp = np.ones(n, bool); notp[p] = False
    K = R & (w <= 16) & A[F] & A[b.L] & notp
    tr, tt, tl = b.tour(R)
    lit = tl == 1
    s, l = runs_of_true(lit)
    kl = K[tr] & lit
    ks, kL = runs_of_true(kl)
    lc, lv = hist(l); kc, kv = hist(kL)
    r = dict(id=i, m=m, lit_visits=int(lit.sum()), lit_streaks=len(l), K_lit_visits=int(kl.sum()), K_lit_stretches=len(kL),
             pack16=int((16 * (l // 16)).sum()), pack8=int((8 * (l // 8)).sum()), pack32=int((32 * (l // 32)).sum()),
             streaks_ge16=int((l >= 16).sum()), streaks_ge8=int((l >= 8).sum()), streaks_ge32=int((l >= 32).sum()),
             lit_hist_c=lc, lit_hist_v=lv, K_hist_c=kc, K_hist_v=kv,
             K_pack16=int((16 * (kL // 16)).sum()))
    rows.append(r)
with open(sys.argv[2], "w") as f:
    for r in rows: f.write(json.dumps(r) + "\n")
tot = {k: sum(r[k] for r in rows) for k in rows[0] if k not in ("id",) and not isinstance(rows[0][k], list)}
for k in ("lit_hist_c", "lit_hist_v", "K_hist_c", "K_hist_v"):
    tot[k] = [sum(r[k][j] for r in rows) for j in range(len(EDGES) - 1)]
print(json.dumps(tot))
print("length classes:", [f"[{a},{b_})" for a, b_ in zip(EDGES[:-1], EDGES[1:])])
print(f"# {len(ids)} blocks {time.time() - t0:.1f} s", file=sys.stderr)
