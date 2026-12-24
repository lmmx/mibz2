"""kempa-lz: whole-corpus K_tau (Kempa tau-runs = labelled pieces of LF^tau), translation-only pieces, and
F-side k-mer classes d_k, per block. ANALYSIS ONLY (lcp is an oracle; K_tau uses only L).

usage: python3 -B kempa_K233.py OUT.tsv fit|held|all
"""
from __future__ import annotations

import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/kempa-lz")
import blocks as B  # noqa: E402
from kempa_counts import lcs_left  # noqa: E402

TAUS = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64]
KS = [8, 16, 24, 32, 48, 64, 96]

if __name__ == "__main__":
    dst, which = sys.argv[1], sys.argv[2]
    fit, held = B.split()
    ids = dict(fit=fit, held=held, all=fit + held)[which]
    t0 = time.time()
    with open(dst, "w") as f:
        f.write("\t".join(["id", "n", "r", "m"] + [f"K{t}" for t in TAUS] + [f"KT{t}" for t in TAUS]
                          + [f"d{k}" for k in KS]) + "\n")
        for i in ids:
            b = B.load(i)
            n = b.n
            head, lcs = lcs_left(b)
            hist = np.bincount(np.minimum(lcs, 4096), minlength=4097)
            cum = np.cumsum(hist)
            lf = b.lf()
            cur = np.arange(n, dtype=np.int64)
            tt = 0
            KT = []
            for t in TAUS:
                while tt < t:
                    cur = lf[cur]
                    tt += 1
                KT.append(int(1 + np.count_nonzero(cur[1:] != cur[:-1] + 1)))
            lcp = b.lcp
            row = [i, n, int(head.sum()), int(b.open_retained().sum())] + [int(cum[t - 1]) for t in TAUS] + KT \
                + [int(np.count_nonzero(lcp < k)) for k in KS]
            f.write("\t".join(map(str, row)) + "\n")
            f.flush()
    print(which, len(ids), "blocks", round(time.time() - t0, 1), "s")
