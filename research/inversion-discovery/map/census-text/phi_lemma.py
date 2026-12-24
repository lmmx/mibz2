#!/usr/bin/env python3
"""Lemma L3 check: cyclic Phi (sa[isa[i]-1], row 0 -> row n-1) maps each head-cut phrase [h, h') (cuts at
sa[run heads]) onto the tail-cut phrase (cuts at sa[run tails]) starting at Phi(h), with the same length.
usage: python3 phi_lemma.py [ids...] (default 8 blocks); prints ALL OK"""
import pathlib, sys
import numpy as np
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools"))
import blocks as B
ok = True
for i in [int(x) for x in sys.argv[1:]] or [1, 41, 47, 387, 399, 305, 5, 120]:
    b = B.load(i); st, ln, _ = b.runs(); n = b.n; sa = b.sa.astype(np.int64); isa = b.isa()
    H = np.sort(sa[st]); Lh = np.diff(np.append(H, H[0] + n))
    Tl = np.sort(sa[st + ln - 1]); Lt = np.diff(np.append(Tl, Tl[0] + n))
    tl = dict(zip(Tl.tolist(), Lt.tolist()))
    phi = sa[(isa[H] - 1) % n]
    same = all(tl.get(int(p), -1) == int(l) for p, l in zip(phi, Lh)) and (np.sort(Lh) == np.sort(Lt)).all()
    print(i, same); ok &= bool(same)
print("ALL OK" if ok else "FAIL")
