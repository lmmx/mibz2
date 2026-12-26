"""Baseline per-block census for W1 grounding (E0 exact counts on captures; oracle-derived where noted).

Per block: n, r, thin runs, strips, m (Open retained rows), visits' word-length classes, distinct return words,
intrinsic (maximal) bands, rows per thin run, literal-visit share, longest literal streak, and the share of
text bytes inside words > 16 B. Usage: python3 census/base.py SSET [train|held|all] > out.tsv
"""
import sys
from multiprocessing import Pool

import numpy as np

sys.path.insert(0, __file__.rsplit("/census/", 1)[0] + "/tools")
sys.path.insert(0, __file__.rsplit("/", 1)[0])
import blocks as B  # noqa: E402
import bands as BD  # noqa: E402

COLS = ["sset", "id", "n", "r", "thin_runs", "strips", "m", "words_distinct", "lit_visits", "short_visits",
        "long_visits", "long_bytes", "max_word", "bands_max", "lit_bands_max", "rows_per_thin_run",
        "lit_streak_max", "lit_streak_mean"]


def one(args):
    sset, i = args
    b = B.load(i, sset)
    st, ln, _ = b.runs()
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)
    T = b.T
    m = len(rows)
    lit = lens == 1
    long_ = lens > 16
    # distinct words: hash spans with a rolling polynomial over the cyclic text
    n = b.n
    TT = np.concatenate([T, T[: int(lens.max()) + 1]]).astype(np.uint64)
    h = np.zeros(m, np.uint64)
    P = np.uint64(1099511628211)
    for k in range(int(lens.max())):
        live = lens > k
        if not live.any():
            break
        h[live] = h[live] * P + TT[(t[live] + k) % (n + int(lens.max()) + 1)] + np.uint64(1)
    words = len(set(zip(h.tolist(), lens.tolist())))
    d = BD.bands(b, mask)
    # literal streaks in text order (consecutive literal visits)
    edges = np.flatnonzero(np.diff(np.concatenate(([0], lit.astype(np.int8), [0]))))
    streaks = edges[1::2] - edges[::2]
    thin = int((ln <= 16).sum())
    return [sset, i, n, len(st), thin, int((ln > 16).sum()), m, words, int(lit.sum()),
            int(((lens > 1) & ~long_).sum()), int(long_.sum()), int(lens[long_].sum()), int(lens.max()),
            d["bands"], d["literal_bands"], round(float(mask.sum() - 1) / max(thin, 1), 4),
            int(streaks.max()) if len(streaks) else 0, round(float(streaks.mean()), 3) if len(streaks) else 0]


if __name__ == "__main__":
    sset = sys.argv[1]
    which = sys.argv[2] if len(sys.argv) > 2 else "train"
    tr, he = B.split(sset)
    ids = {"train": tr, "held": he, "all": tr + he}[which]
    print("\t".join(COLS))
    with Pool(4) as p:
        for row in p.imap(one, [(sset, i) for i in ids]):
            print("\t".join(map(str, row)), flush=True)
