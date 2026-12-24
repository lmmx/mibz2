"""identifier-core R2: context-class census on captured blocks (analysis; sa/T are oracles for CHECKS only).

Class rules are functions of run-space quantities a decoder has in Pass 1 / seal:
  row x, its maximal L run (s, w, c): L[x] = c, width w; F[x] = bucket of x (C array from the histogram);
  thin = w <= 16 (Open's retained set R = thin rows + p);
  lit(x) = psi(x) in R  (x's Open return word is the single byte F[x]; = Open's literal bands, code < 256).
psi is computed here by the stable argsort (= C[c] + occurrence count, run-space exact); the tour (sa) is
used only to place visits in time order for the stitch/coverage measurements and to check lit == (len==1).

Rules (all exclude the primary row p):
  lit        : lit                                  (seal-time: literal bands)
  litA       : lit & A[F]                           (seal-time: literal bands in buckets of A)
  litAA      : lit & A[F] & A[L]                    (seal-time + per-row L byte)
  p1AA       : thin & A[F] & A[L]                   (Pass-1 decidable per run; may include non-literal rows)
  p1AA1      : w == 1 & A[F] & A[L]                 (Pass-1, width-1 runs only)
  rA         : R & A[F]                             (F-bucket class: whole D-ranges of the A buckets; no Pass-1 test)
  for A in {id = [0-9a-fA-F$-], hex = [0-9a-fA-F], lhex = [0-9a-f]}
Reference identifier set I (census-tour 2.2): literal visits in maximal literal streaks >= 32 (tour order).

usage: census.py IDS|s12|all [out.jsonl]
"""
import sys, json, time
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np

S12 = [47, 120, 194, 85, 5, 41, 359, 367, 305, 321, 399, 387]
arg = sys.argv[1]
ids = S12 if arg == "s12" else (B.ids() if arg == "all" else [int(x) for x in arg.split(",")])
out = sys.argv[2] if len(sys.argv) > 2 else None

def aset(chars):
    a = np.zeros(256, bool)
    for ch in chars: a[ch] = True
    return a
ALPH = {"id": aset(b"0123456789abcdefABCDEF$-"), "hex": aset(b"0123456789abcdefABCDEF"),
        "lhex": aset(b"0123456789abcdef")}

def runs_of_true(v):
    """maximal runs of True in a 1-D bool array (linear): starts, lengths"""
    d = np.diff(np.concatenate(([0], v.astype(np.int8), [0])))
    s = np.flatnonzero(d == 1); e = np.flatnonzero(d == -1)
    return s, e - s

def cyc_stretches(v):
    """number of maximal True runs on the CYCLIC sequence v (0 if all True / none)"""
    if v.all() or not v.any(): return 0
    return int((v & ~np.roll(v, 1)).sum())

def analyse(i):
    b = B.load(i); n, p = b.n, b.p
    st, ln, by = b.runs()
    w = np.repeat(ln, ln)
    R = b.open_retained(); m = int(R.sum())
    psi = b.psi()
    cnt = np.bincount(b.L, minlength=256)
    F = np.repeat(np.arange(256, dtype=np.uint8), cnt)
    L = b.L
    lit = R & R[psi]
    tr, tt, tl = b.tour(R)
    assert (lit[tr] == (tl == 1)).all(), "lit != (return word length 1)"
    # reference set I: literal visits in maximal literal streaks >= 32 (linear tour order, as census-tour)
    s, l = runs_of_true(tl == 1)
    Iv = np.zeros(m, bool)
    for a, c in zip(s[l >= 32], l[l >= 32]): Iv[a:a + c] = True
    nI = int(Iv.sum())
    notp = np.ones(n, bool); notp[p] = False
    res = dict(id=i, n=n, m=m, r=len(st), thin_runs=int((ln <= 16).sum()), w1_runs=int((ln == 1).sum()),
               lit_visits=int(lit.sum()), I=nI)
    thin = R & (w <= 16)
    for an, A in ALPH.items():
        AF, AL = A[F], A[L]
        rules = {f"lit": lit & notp,
                 f"litA_{an}": lit & AF & notp,
                 f"litAA_{an}": lit & AF & AL & notp,
                 f"p1AA_{an}": thin & AF & AL & notp,
                 f"p1AA1_{an}": thin & (w == 1) & AF & AL & notp,
                 f"rA_{an}": R & AF & notp}
        for name, K in rules.items():
            if name == "lit" and an != "id": continue
            kv = K[tr]                                   # K membership of each visit (tour order)
            k = int(kv.sum())
            strs = cyc_stretches(kv)
            ks, kl = runs_of_true(kv)
            d = dict(K=k, cov=int((kv & Iv).sum()), false=int((kv & ~Iv).sum()), stretches=strs,
                     nonlit=int((kv & (tl != 1)).sum()), bytes=int(tl[kv].sum()),
                     in_str16=int(kl[kl >= 16].sum()), in_str32=int(kl[kl >= 32].sum()),
                     str_le2=int((kl <= 2).sum()),
                     Isucc=int((Iv & np.roll(kv, -1)).sum()),   # I visits whose next visit (cyclic) is in K
                     # runs carrying K rows (Pass-1 class work is per run; count runs with >= 1 K row)
                     runs_K=int(len(np.unique(np.searchsorted(st, np.flatnonzero(K), side="right")))))
            res[name] = d
    return res

tot = None
rows = []
t0 = time.time()
for i in ids:
    r = analyse(i); rows.append(r)
    if out is None:
        print(i, r["m"], r["I"], {k: (v["K"], v["cov"], v["stretches"]) for k, v in r.items() if isinstance(v, dict)})
if out:
    with open(out, "w") as f:
        for r in rows: f.write(json.dumps(r) + "\n")
print(f"{len(ids)} blocks, {time.time() - t0:.1f} s", file=sys.stderr)
