"""R3 RANKING-1: where the visit-contraction levers act (union ceiling of M2 / RIF / C-thin / lazy claims).

Mechanism-side counts use runs + p only (thin run widths, LIMIT 16).  The twin count uses psi (ANALYSIS ORACLE,
counting only): a retained row x is a twin of x-1 when both are retained, psiR(x) == psiR(x-1) + 1 and their return
paths have equal length (parallel translation).  Twins are then attributed to the width class of x's thin L-run.
usage: python3 wide_mass.py ID ... (<= 8 ids)
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

LIMIT = 16
CLASSES = [(1, 1), (2, 5), (6, 7), (8, 16)]


def one(i):
    b = B.load(i)
    L = np.asarray(b.L)
    n, p = int(b.n), int(b.p)
    head = np.ones(n, bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    w = np.diff(np.append(st, n))
    thin = w <= LIMIT
    # retained mask from runs + p (thin runs, plus p if it lies in a thick run)
    R = np.zeros(n, bool)
    run_of = np.repeat(np.arange(len(st)), w)
    R[thin[run_of]] = True
    R[p] = True
    m = int(R.sum())
    width_of_row = w[run_of]
    out = dict(block=i, n=n, m=m, thin_runs=int(thin.sum()), strips=int((~thin).sum()))
    for lo, hi in CLASSES:
        sel = thin & (w >= lo) & (w <= hi)
        out[f"rows_w{lo}_{hi}"] = int(w[sel].sum())
        out[f"nonhead_w{lo}_{hi}"] = int((w[sel] - 1).sum())
        out[f"runs_w{lo}_{hi}"] = int(sel.sum())
    # ---- analysis oracle: first return psiR and path lengths
    psi = b.psi()
    xs = np.flatnonzero(R)
    y = psi[xs].copy()
    ln = np.ones(len(xs), np.int64)
    act = ~R[y]
    idx = np.flatnonzero(act)
    while idx.size:
        y[idx] = psi[y[idx]]
        ln[idx] += 1
        idx = idx[~R[y[idx]]]
    # twins in row order among row-adjacent retained rows (x-1, x both retained)
    adj = xs[1:] == xs[:-1] + 1
    tw = adj & (y[1:] == y[:-1] + 1) & (ln[1:] == ln[:-1])
    tw_rows = xs[1:][tw]
    out["twins"] = int(tw.sum())
    wr = width_of_row[tw_rows]
    for lo, hi in CLASSES:
        out[f"twins_w{lo}_{hi}"] = int(((wr >= lo) & (wr <= hi) & (wr <= LIMIT)).sum())
    out["twins_in_thick_or_p"] = int((wr > LIMIT).sum())
    # literal visits (word length 1) by class
    lit = ln == 1
    wx = width_of_row[xs]
    for lo, hi in CLASSES:
        out[f"literal_w{lo}_{hi}"] = int((lit & (wx >= lo) & (wx <= hi)).sum())
    out["literal"] = int(lit.sum())
    out["long_visits"] = int((ln > 16).sum())
    out["sum_len"] = int(ln.sum())
    return out


if __name__ == "__main__":
    ids = [int(a) for a in sys.argv[1:]]
    assert len(ids) <= 8
    for i in ids:
        print(json.dumps(one(i)), flush=True)
