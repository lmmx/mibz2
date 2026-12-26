"""E0 census for the COMPOSITION variant (keep Open's constructor, induce Psi_X from Psi_R): how many X rows are
Open-retained, and how many Open visits an induction must walk (one representative per SPI piece; one walk per
distinct SPI word to spell the dictionary from Open codes). TRAIN / DEV only.
usage: python3 tools/compose_census.py SSET ID..."""
import sys

import numpy as np

sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B  # noqa: E402

sset, ids = sys.argv[1], [int(x) for x in sys.argv[2:]]
tr, he = B.split(sset)
assert all(i in tr for i in ids), "TRAIN/DEV only"
tot = dict(V=0, m=0, XinR=0, piece_walk=0, word_walk=0, pieces=0, D=0, notR_offset=0)
for i in ids:
    b = B.load(i, sset)
    R = b.open_retained(16)
    X = b.L == ord(",")
    X[b.p] = True
    rowsX, tX, lenX = b.tour(X)
    rowsR, tR, _ = b.tour(R)
    V = len(rowsX)
    # X-rank of each X row (rank among X rows in row order); psi_X in X-rank coordinates along the tour
    xr = np.cumsum(X) - 1
    seq = xr[rowsX]                         # X-ranks in tour (text) order
    succ = np.empty(V, np.int64)
    succ[seq] = np.roll(seq, -1)            # Psi_X(y) = next X-rank in text order
    T = b.T
    # word of each tour visit (bytes from tX[k] to tX[k+1])
    starts = tX
    words = [T[s:s + l].tobytes() for s, l in zip(starts, lenX)]
    wid_of_visit = {}
    code = np.empty(V, np.int64)
    for k, w in enumerate(words):
        code[k] = wid_of_visit.setdefault(w, len(wid_of_visit))
    code_by_rank = np.empty(V, np.int64)
    code_by_rank[seq] = code
    # maximal pieces in X-rank order: same code and consecutive successor
    brk = np.ones(V, bool)
    brk[1:] = (code_by_rank[1:] != code_by_rank[:-1]) | (succ[1:] != succ[:-1] + 1)
    piece_start = np.flatnonzero(brk)
    # Open visits spanned by a visit's word: R times in [tX[k], tX[k] + lenX[k])
    lo = np.searchsorted(tR, tX, "left")
    hi = np.searchsorted(tR, tX + lenX, "left")
    span = hi - lo                           # R visits starting inside the SPI word
    inR = R[rowsX]
    span_full = span + (~inR)                # a non-retained X row also needs the Open word it starts inside
    span_by_rank = np.empty(V, np.int64)
    span_by_rank[seq] = span_full
    first_visit_of_code = {}
    for k in range(V):
        first_visit_of_code.setdefault(code[k], k)
    tot["V"] += V
    tot["m"] += int(R.sum())
    tot["XinR"] += int(inR.sum())
    tot["notR_offset"] += int((~inR).sum())
    tot["pieces"] += len(piece_start)
    tot["piece_walk"] += int(span_by_rank[piece_start].sum())
    tot["D"] += len(wid_of_visit)
    tot["word_walk"] += int(sum(span_full[k] for k in first_visit_of_code.values()))
    print(sset, i, "V", V, "m", int(R.sum()), "X in R %.4f" % inR.mean(), "pieces", len(piece_start),
          "piece walk", int(span_by_rank[piece_start].sum()), "D", len(wid_of_visit), flush=True)
t = tot
print("TOTAL", t)
print("X in R share %.4f; Open visits per piece walk %.3f; per distinct word %.3f; induction walk / m %.4f" % (
    t["XinR"] / t["V"], t["piece_walk"] / t["pieces"], t["word_walk"] / t["D"], (t["piece_walk"] + t["word_walk"]) / t["m"]))
