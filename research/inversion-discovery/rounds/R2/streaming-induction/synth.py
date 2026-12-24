"""Exactness of bucket-front induction on random columns (any L defines LF; multi-cycle columns exercise selfClose).

For each case: random runs over a small alphabet, random primary row p, LIMIT in {1,2,3,4,8,16}.  Reference = Open's
right-end elimination on dsl's arena, cut at I-bucket boundaries (fronts.open_bands).  Candidates = fronts.bucket_front
with schedules online / online_closed / online_fifo / offline / single.  A case passes iff every candidate's final
(I-start, D-start, width, word) set equals the reference.  Also checks the reference against a brute-force first return
of LF to R computed row by row (word = the bytes L of the thick rows passed, in Open's stored order).
"""
import random
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R2/streaming-induction")
import fronts as FR  # noqa: E402
import dsl  # noqa: E402  (fronts put bulk-operation-synthesis's dsl in sys.modules)


class Fake:
    def __init__(self, L, p):
        self.L = np.array(L, np.uint8)
        self.n = len(L)
        self.p = p


def brute(L, p, limit):
    """First return of LF to R: for x in R (I order), follow LF through thick rows; band list by maximal pieces."""
    n = len(L)
    L = np.array(L)
    cnt = np.bincount(L, minlength=256)
    C = np.concatenate(([0], np.cumsum(cnt)))
    occ = np.zeros(256, np.int64)
    lf = np.empty(n, np.int64)
    for i in range(n):
        c = L[i]
        lf[i] = C[c] + occ[c]
        occ[c] += 1
    # retained rows: maximal runs of width <= limit, plus p
    keep = np.zeros(n, bool)
    i = 0
    while i < n:
        j = i
        while j < n and L[j] == L[i]:
            j += 1
        if j - i <= limit:
            keep[i:j] = True
        i = j
    keep[p] = True
    R = np.flatnonzero(keep)
    D = {int(x): k for k, x in enumerate(R)}
    order = sorted(R.tolist(), key=lambda x: (L[x], x))   # I order
    res = []
    for k, x in enumerate(order):
        y = int(lf[x])
        word = []
        while not keep[y]:
            word.append(int(L[y]))
            y = int(lf[y])
        # Open stores node words in reverse traversal order (word[x] + word[y], y traversed first)
        res.append((k, D[y], tuple(reversed(word))))
    return res


def bands_to_rows(bands):
    out = []
    for s, d, w, word in bands:
        for i in range(w):
            out.append((s + i, d + i, word))
    return sorted(out)


def case(rng):
    sig = rng.randint(1, 4)
    nr = rng.randint(1, 60)
    runs = []
    prev = None
    for _ in range(nr):
        c = rng.randrange(sig)
        if c == prev and sig > 1:
            c = (c + 1) % sig
        w = rng.choice([1, 1, 1, 2, 3, 5, 9, 17, 30, rng.randint(1, 40)])
        runs.append((c, w))
        prev = c
    # merge equal neighbours into maximal runs (sig == 1)
    mr = []
    for c, w in runs:
        if mr and mr[-1][0] == c:
            mr[-1] = (c, mr[-1][1] + w)
        else:
            mr.append((c, w))
    L = [c for c, w in mr for _ in range(w)]
    p = rng.randrange(len(L))
    limit = rng.choice([1, 2, 3, 4, 8, 16])
    return mr, L, p, limit


def main(ncases, seed):
    rng = random.Random(seed)
    bad = 0
    stats = dict(cases=0, selfclose_cases=0, multi_cycle=0)
    for t in range(ncases):
        mr, L, p, limit = case(rng)
        b = Fake(L, p)
        pieces = dsl.split_pieces(tuple(mr), p, limit)
        m = int(sum(w for _p, _c, w, k in pieces if k))
        ref, ost = FR.open_bands(b, pieces, m)
        ok = bands_to_rows(ref) == brute(L, p, limit)
        for sched, single, co, ff in (("online", False, False, False), ("online", False, True, False),
                                      ("online", False, False, True), ("offline", False, False, False),
                                      ("offline", True, False, False)):
            fin, st = FR.bucket_front(b, pieces, m, schedule=sched, single=single, closed_only=co, fifo=ff)
            ok = ok and (fin == ref)
            if st["self"]:
                stats["selfclose_cases"] += 1
        stats["multi_cycle"] += int(ost["self"] > 0)
        stats["cases"] += 1
        if not ok:
            bad += 1
            if bad <= 3:
                print("MISMATCH", dict(runs=mr, p=p, limit=limit))
    print(dict(bad=bad, **stats))
    return bad


if __name__ == "__main__":
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 500
    sd = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    sys.exit(1 if main(n, sd) else 0)
