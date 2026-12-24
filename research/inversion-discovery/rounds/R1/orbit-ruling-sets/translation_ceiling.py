"""Ceiling for ANY translation dedup (any shift d, free detection): a row x can be derived from a partner y
only if W_x = W_y and psiR(x) - x = psiR(y) - y (successor = partner's successor + (x - y)). Every class
(c = psiR(x) - x, word) needs >= 1 walked row, so removable visits <= m - #classes. d = 1 twins = m - P_1.
Also: removable visit COST ceiling (pf prices) when every removable row is removed for free."""
import json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/orbit-ruling-sets")
import ors
import blocks as B

acc = dict(m=0, twins=0, removable=0, long_m=0, long_removable=0)
for i in [int(x) for x in sys.argv[1:]]:
    b = B.load(i)
    P = ors.prep(b)
    m, psiR, ell = P["m"], P["psiR"], P["ell"]
    h = ors.prefix_hasher(b.T)
    t0 = P["tt"][P["jof"]]                    # text position of each R row
    h1, h2 = h(t0, ell.astype(np.int64))
    c = psiR.astype(np.int64) - np.arange(m, dtype=np.int64)
    key = np.stack([c, ell.astype(np.int64), h1.view(np.int64), h2.view(np.int64)], 1)
    _, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True)
    inv = inv.ravel()
    classes = len(first)
    longmask = ell > 16                       # long visits = return words > 16 bytes (census convention)
    keep = np.zeros(m, bool); keep[first] = True
    rec = dict(id=i, m=m, twins=int(P["twin"].sum()), removable=int(m - classes),
               long_m=int(longmask.sum()), long_removable=int((longmask & ~keep).sum()))
    print(json.dumps(rec), flush=True)
    for k in acc: acc[k] += rec[k]
print("AGG", json.dumps(acc))
print(f"twins {acc['twins']/acc['m']:.4f} m; any-shift translation removable <= {acc['removable']/acc['m']:.4f} m; "
      f"long removable {acc['long_removable']/max(1,acc['long_m']):.3f} of long visits")
