"""Changed premise: LZ-like parse whose phrase starts are chosen (not greedy) so their rows lie in thin runs.
Copy validity is prefix-closed, so a phrase from s may be cut at any s' in (s, s+reach]. Jump-game greedy:
next start = allowed position in (s, e] maximising its own end; forced boundary at e if none allowed.
Analysis oracle only (sa, lcp)."""
import sys, json, numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R1/visit-lower-bound')
import blocks as B, lz
for i in map(int, sys.argv[1:]):
    b = B.load(i); n = b.n
    sa = b.sa.astype(np.int64); isa = b.isa()
    P = lz.psv_nsv(b.sa, b.lcp)
    psv, psl, nsv, nsl = P
    rows = isa  # row of text pos t
    a = np.where(psv[rows] >= 0, psl[rows], 0); c = np.where(nsv[rows] >= 0, nsl[rows], 0)
    l = np.minimum(np.maximum(a, c), n - np.arange(n)); L = np.maximum(l, 1)
    end = np.arange(n) + L  # exclusive end of phrase from t
    st, ln, by = b.runs()
    thinrow = np.repeat(ln <= 16, ln); thinrow[b.p] = True
    allowed = thinrow[rows]
    allowed[0] = True
    endA = np.where(allowed, end, -1)
    # sparse table not needed: python loop over phrases with argmax over window (windows short on avg)
    endl = endA.tolist(); el = end.tolist()
    s = 0; starts = [0]; forced = 0
    while True:
        e = el[s]
        if e >= n: break
        w = endA[s+1:e+1]
        k = int(np.argmax(w))
        if w[k] > 0:
            s = s + 1 + k
        else:
            s = e; forced += 1
        starts.append(s)
    starts = np.array(starts)
    run_of = np.repeat(np.arange(len(st)), ln)
    srow = rows[starts]
    thick = ~thinrow[srow]
    need = np.unique(run_of[srow[thick]])
    X_thick = int(ln[need].sum())
    # greedy reference
    g = 0; t = 0
    while t < n: g += 1; t = el[t]
    print(json.dumps(dict(id=i, n=n, m=int(thinrow.sum()), zA=g, z_reloc=len(starts), forced_thick=int(thick.sum()),
                          X_run_reloc=int(thinrow.sum()) + X_thick)), flush=True)
