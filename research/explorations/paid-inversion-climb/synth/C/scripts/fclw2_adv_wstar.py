#!/usr/bin/env python3
"""fclw2_adv_wstar.py: W* (composed kid-forest word) storage and walk length on near-periodic blocks at LIMIT 16.
A random base of length P repeated R times plus a one-byte tail: single LF cycle, deep kid forest.
    python3 fclw2_adv_wstar.py
"""
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import fclw2_adv as A  # noqa: E402

rng = np.random.default_rng(7)
for P, R, alpha in ((300, 30, 4), (300, 300, 4), (1000, 100, 4), (100, 2000, 4), (2000, 100, 16), (20, 10000, 3)):
    base = bytes(rng.integers(97, 97 + alpha, P, dtype=np.uint8))
    s = base * R + b"!"
    L, p = A.bwt_cyclic(s)
    n = len(L)
    st = A.strips_limit16(L, p)
    thin = np.ones(n, bool)
    for f, _t, ww, _c in st.tolist():
        thin[f:f + ww] = False
    cnt = np.bincount(L, minlength=256)
    C = np.concatenate([[0], np.cumsum(cnt)])
    fs = np.zeros(n + 1, bool); fs[C[:-1][cnt > 0]] = True
    try:
        r = A.fclw2(n, st, thin, fs, cap_iter=50_000_000)
        J = A.jrows(n, st)
        ok, _ = A.check_rows(r, A.reference_rows(L, thin, J))
        out = dict(P=P, R=R, n=n, ns=r["ns"], m=r["m"], dom_kids=r["dom_kids"], kid_depth_max=r["kid_depth_max"],
                   wst_bytes=r["wst_bytes"], wst_per_strip=round(r["wst_bytes"] / max(1, r["ns"]), 1),
                   wst_max=r["wst_max"], fw_bytes=r["fw_bytes"], locates=r["locates"],
                   jump_word_bytes=r["jump_word_bytes"], exact=ok)
    except A.Cycle as e:
        out = dict(P=P, R=R, n=n, status=f"cycle {e}")
    print(json.dumps(out), flush=True)
