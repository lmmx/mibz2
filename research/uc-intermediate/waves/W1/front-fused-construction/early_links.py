"""EL bound (killed sketch): with C granted FREE (oracle), how many links could the fused front
write itself, run-level, at the time it emits a thin run?

Push form: thin run of byte a at rows [s, s+w) (retained ranks [r, r+w)); its LF image is the
F-row run [f, f+w), f = C[a] + rank_a(s). If f + w <= s (already streamed) and every image row is
retained, the run's w links are edges[rr(f)+i] = a<<bits | (r+i): one run-level record.
Counts (E0, exact, train): thin runs, rows, push-eligible runs and rows; literal links overall.
Usage: python3 early_links.py [N|all]
"""
import sys
from multiprocessing import Pool

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
import blocks as B  # noqa: E402


def one(i):
    b = B.load(i, "x1")
    st, ln, by = b.runs()
    mask = b.open_retained()
    lf = b.lf()
    thin = ln <= 16
    s, w = st[thin], ln[thin]
    f = lf[s]
    cs = np.concatenate(([0], np.cumsum(mask.astype(np.int64))))  # retained prefix counts
    allret = (cs[f + w] - cs[f]) == w
    early = (f + w <= s) & allret
    y = np.flatnonzero(mask)
    lit = mask[lf[y]]
    return dict(id=i, thin_runs=int(thin.sum()), thin_rows=int(w.sum()), lit=int(lit.sum()), m=int(mask.sum()),
                img_allret_runs=int(allret.sum()), img_allret_rows=int(w[allret].sum()),
                early_runs=int(early.sum()), early_rows=int(w[early].sum()))


if __name__ == "__main__":
    tr, _ = B.split("x1")
    arg = sys.argv[1] if len(sys.argv) > 1 else "24"
    ids = tr if arg == "all" else [tr[k] for k in np.linspace(0, len(tr) - 1, int(arg)).astype(int)]
    with Pool(4) as p:
        rows = p.map(one, ids)
    import json
    for r in rows:
        print(json.dumps(r))
    S = {k: sum(r[k] for r in rows) for k in rows[0] if k != "id"}
    print(f"# {len(rows)} train blocks: m {S['m']} literal links {S['lit']} ({S['lit'] / S['m']:.4f})")
    print(f"# thin runs {S['thin_runs']} rows {S['thin_rows']}; image all retained: runs {S['img_allret_runs'] / S['thin_runs']:.4f}"
          f" rows {S['img_allret_rows'] / S['m']:.4f} of m")
    print(f"# push-early (f+w <= s, all retained): runs {S['early_runs'] / S['thin_runs']:.4f}, rows {S['early_rows'] / S['m']:.4f} of m, "
          f"{S['early_rows'] / S['lit']:.4f} of literal links; rows per early run {S['early_rows'] / max(S['early_runs'], 1):.3f}")
