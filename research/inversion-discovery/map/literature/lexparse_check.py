"""Sanity check (ANALYSIS ONLY): every lex-parse phrase of one block copies exactly from Phi(i) cyclically,
and no phrase can be extended (T[i+l] != T[Phi(i)+l]) unless clipped at n."""
import sys
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import numpy as np
import blocks as B
b = B.load(B.split()[1][0]); n = b.n; T = b.T.astype(np.int64); TT = np.concatenate([T, T])
isa = np.empty(n, np.int64); isa[b.sa] = np.arange(n); ell = b.lcp[isa].astype(np.int64)
i = 0; bad = 0; ext = 0; k = 0
while i < n:
    l = int(ell[i]); x = isa[i]
    if l > 0:
        src = int(b.sa[x - 1]); L = min(l, n - i)
        bad += int(not np.array_equal(TT[i:i+L], TT[src:src+L]))
        ext += int(L == l and TT[i+l] == TT[src+l])
    i += max(min(l, n - i), 1); k += 1
print(f"block {b.id}: phrases {k}, copy mismatches {bad}, extendable {ext}")
