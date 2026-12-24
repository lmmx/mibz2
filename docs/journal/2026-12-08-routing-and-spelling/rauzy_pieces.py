"""Shared helpers for the 17:01Z checks: LF of a column, the piece counts r_k of pi^k (maximal row intervals on
which pi^k is a translation and the k bands read are constant), and the exact minimum number of right-handed
Rauzy steps (any legal corner, any order) by memoised search. Run directly for the U_min census:
U_min = OPT - (r_2 - 1) on all single-cycle columns, binary up to length 12 and ternary up to 8."""

import collections, os, sys
from functools import lru_cache
from itertools import product

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rauzy_lane_packet_check import geometry, moves, step, Band


def lf_of(col):
    n = len(col)
    order = sorted(range(n), key=lambda i: (col[i], i))
    lf = [0] * n
    for pos, i in enumerate(order):
        lf[i] = pos
    return lf


def pieces(col, k):
    n = len(col)
    lf = lf_of(col)
    cnt = 1

    def sig(x):
        w = []
        y = x
        for _ in range(k):
            w.append(col[y])
            y = lf[y]
        return tuple(w), y

    prev = sig(0)
    for x in range(1, n):
        s = sig(x)
        if not (s[0] == prev[0] and s[1] == prev[1] + 1):
            cnt += 1
        prev = s
    return cnt


def opt(bands):
    key = lambda b: tuple(sorted((i, (v.top, v.bottom, v.width)) for i, v in b.items()))

    @lru_cache(None)
    def go(state):
        b = {i: Band(*v) for i, v in state}
        ms = moves(b)
        if not ms:
            return 0
        best = 10**9
        for m in ms:
            c = dict(b)
            step(c, m)
            best = min(best, 1 + go(key(c)))
        return best

    return go(key(bands))


def single_cycle_columns(spec=((2, 12), (3, 8))):
    for alphabet, limit in spec:
        for n in range(3, limit + 1):
            for col in product(range(alphabet), repeat=n):
                b = geometry(col)
                if b:
                    yield col, b


if __name__ == "__main__":
    rows = []
    for col, b in single_cycle_columns():
        rk = [None] + [pieces(col, k) for k in range(1, 5)]
        rows.append((rk, opt(b)))
    print("single-cycle columns:", len(rows))
    print("OPT < r_2 - 1 anywhere:", sum(S < rk[2] - 1 for rk, S in rows))
    print(
        "U_min distribution:",
        sorted(collections.Counter(S - (rk[2] - 1) for rk, S in rows).items()),
    )
    print(
        "r_3 - 2 r_2 + r_1 > 0 anywhere (concavity forbids it):",
        sum(rk[3] - 2 * rk[2] + rk[1] > 0 for rk, _ in rows),
    )
