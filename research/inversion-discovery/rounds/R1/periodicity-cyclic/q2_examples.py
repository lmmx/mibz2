"""print the most common tandem stretches (period q, exact text) on one block: what Wikidata repeats"""
import sys
from collections import Counter
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
i = int(sys.argv[1]); Q = 512
b = B.load(i); T = b.T
cnt = Counter(); byq = Counter(); maxl = Counter()
for q in range(1, Q + 1):
    E = T[:-q] == T[q:]
    e = np.concatenate(([0], E.view(np.int8), [0])); d = np.diff(e)
    st = np.flatnonzero(d == 1); ln = np.flatnonzero(d == -1) - st
    k = ln >= q
    for s, l in zip(st[k][:4000], ln[k][:4000]):
        txt = bytes(T[s:s + q + l]).decode('latin1')
        cnt[(q, txt[:60])] += 1
    byq[q] = int(k.sum()); maxl[q] = int(ln[k].max()) if k.any() else 0
print("stretches per period (q: count, max copy len):", {q: (byq[q], maxl[q]) for q in sorted(byq) if byq[q]})
for (q, txt), c in cnt.most_common(25):
    print(q, c, repr(txt))
