"""Oracle census 2 (ANALYSIS ONLY): lex-parse phrase sources Phi(i) = sa[isa[i]-1]: share of phrases
(and bytes) whose source starts earlier in the text (left-to-right copyable), phrase-length quantiles,
and how many phrase-start rows are L-run heads (irreducible-LCP rows, Karkkainen-Manzini-Puglisi 2009)."""
import sys
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import numpy as np
import blocks as B

fit, held = B.split()
for k in [fit[0], held[0], held[100]]:
    b = B.load(k); n = b.n
    isa = np.empty(n, np.int64); isa[b.sa] = np.arange(n)
    ell = b.lcp[isa].astype(np.int64); step = np.maximum(ell, 1)
    starts = []; i = 0
    while i < n:
        starts.append(i); i += min(int(step[i]), n - i)
    s = np.array(starts); lens = np.diff(np.append(s, n)); rows = isa[s]
    explicit = ell[s] == 0
    src = np.where(rows > 0, b.sa[np.maximum(rows - 1, 0)].astype(np.int64), -1)
    back = (~explicit) & (src < s)
    head = np.ones(n, bool); head[1:] = b.L[1:] != b.L[:-1]
    print(f"blk {k}: v {len(s)} explicit {int(explicit.sum())} backward-src phrases {back.mean():.3f} "
          f"bytes {lens[back].sum()/n:.3f}; len q10/50/90/99 {np.percentile(lens,[10,50,90,99]).astype(int).tolist()} "
          f"max {lens.max()}; start rows that are L-run heads {head[rows].mean():.3f}")
