"""Check (ANALYSIS ONLY) the Karkkainen-Manzini-Puglisi reducibility rule on the cyclic captures:
PLCP[i] = PLCP[i-1] - 1 whenever row isa[i] is not an L-run head (cyclic i-1, cap n ignored)."""
import sys
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import numpy as np
import blocks as B
for k in (B.split()[0][0], B.split()[1][50]):
    b = B.load(k); n = b.n
    isa = np.empty(n, np.int64); isa[b.sa] = np.arange(n)
    plcp = b.lcp[isa].astype(np.int64)
    head = np.ones(n, bool); head[1:] = b.L[1:] != b.L[:-1]
    prev = np.roll(plcp, 1)
    red = ~head[isa]
    viol = red & (plcp != prev - 1)
    irr = int(head.sum())
    print(f"blk {k}: reducible positions {int(red.sum())}, violations {int(viol.sum())}, "
          f"irreducible rows = r = {irr}, sum of irreducible lcps / n = {plcp[head[isa]].sum()/n:.2f}")
