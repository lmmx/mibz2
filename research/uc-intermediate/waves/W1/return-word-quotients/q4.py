"""Q4 (body B3 count): literal pairs doubled in place after plain wiring, in a fixed total byte order pi.
A literal row x (word = 1 byte a) whose successor y is literal (word = 1 byte c) gets J(x) = pair(a,c) | next(y)
iff pi(a) < pi(c) and y is not an anchor. Patching bytes in increasing pi reads only plain links (exact,
in place). The dead set emerges from the walk's parity (SkipWalk). pi is fitted on TRAIN only (fit mode)
and frozen in pi.json; eval mode reports J-walk visits per block.
Usage: python3 q4.py fit IDS...  > pi.json ;  python3 q4.py eval IDS... (reads pi.json)
"""
import sys, json, os
import numpy as np
HERE = __file__.rsplit("/", 1)[0]
ROOT = HERE.rsplit("/waves/", 1)[0]
sys.path.insert(0, ROOT + "/tools"); sys.path.insert(0, HERE)
import blocks as B
from q3 import jwalk
SSET = os.environ.get("SSET", "x1")


def tour_codes(i):
    b = B.load(i, SSET)
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)
    T = b.T
    byte = T[t].astype(np.int64)           # first byte of each word (= the literal byte when lens == 1)
    lit = lens == 1
    m = len(rows)
    srt = np.flatnonzero(mask)
    rank = np.full(b.n, -1, np.int64); rank[srt] = np.arange(m)
    r = rank[rows]
    root = int(r[0])
    at_r = np.array([(root + (k * m) // 96) % m for k in range(96)])
    tpos = np.empty(m, np.int64); tpos[r] = np.arange(m)
    return byte, lit, np.sort(tpos[at_r])


def fit(ids):
    Wt = np.zeros((256, 256), np.int64)
    for i in ids:
        byte, lit, _ = tour_codes(i)
        ll = lit[:-1] & lit[1:]
        np.add.at(Wt, (byte[:-1][ll], byte[1:][ll]), 1)
    # greedy feedback-arc heuristic + adjacent-swap local search maximising forward weight
    order = list(np.argsort(-(Wt.sum(1) - Wt.sum(0))))
    pos = {a: k for k, a in enumerate(order)}
    def fwd(order):
        p = np.empty(256, np.int64); p[order] = np.arange(256)
        return int(Wt[p[:, None] < p[None, :]].sum())
    best = fwd(order)
    improved = True
    while improved:
        improved = False
        for k in range(255):
            a, c = order[k], order[k + 1]
            d = Wt[c, a] - Wt[a, c]       # swapping makes c before a
            if d > 0:
                order[k], order[k + 1] = c, a
                best += int(d); improved = True
    tot = int(Wt.sum()) - int(np.trace(Wt))
    return dict(order=[int(x) for x in order], forward=best, total_offdiag=tot, total=int(Wt.sum()))


def evaluate(ids, order):
    p = np.empty(256, np.int64); p[np.array(order)] = np.arange(256)
    for i in ids:
        byte, lit, anchor_t = tour_codes(i)
        m = len(byte)
        nb = np.roll(byte, -1); nl = np.roll(lit, -1)
        elig = lit & nl & (p[byte] < p[nb])
        print(json.dumps(dict(id=i, m=m, lit=int(lit.sum()), elig=int(elig.sum()),
                              jw_pi=jwalk(elig, anchor_t))), flush=True)


if __name__ == "__main__":
    mode, ids = sys.argv[1], list(map(int, sys.argv[2:]))
    if mode == "fit":
        print(json.dumps(fit(ids)))
    else:
        evaluate(ids, json.load(open(HERE + "/pi.json"))["order"])
