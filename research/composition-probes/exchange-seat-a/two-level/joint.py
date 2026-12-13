"""Exact two-level lower bound with the parent word KNOWN (2026-12-12-0135-seat-a-forced-level#1).

For a fixed 8-site parent word p (1110 grandparent fully offering), the reader knows p but not
the 16-site child word (fair class, both ends unknown, as at 00:50). It may interleave, in any
adaptive order:
  - paying a parent record j (eligible: grandparent target, the parent cut 0, or a paid parent
    record's successor). Cost 1, no information, since p is known. It pays {j} or the double
    {j, neighbour}, and offers child target 2q + p[q] for every parent pair q it pays;
  - querying a child record exactly as in the 00:50 tile model.
The value is the fewest calls that identify every child word in the worst case. The class
"p known" is a sub-class of the two-level fair class, so this value is a LOWER bound on that
class's minimax. two_level.py gives the UPPER bound max over p of Smart LTR's total = 19.
If this returns 19 for some p, the two-level fair minimax is exactly 19 > 18 = 3/4 x 24: a
net excess forced on every reader.

Decision procedure: test "fits within D calls" for D = 18 (and 17), with memoisation.
"""
import sys
import time
from functools import lru_cache
from itertools import product
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
TM = run_path(str(PROBES / "exchange-seat-a/tile-minimax/tile_minimax.py"))
OBSERVE = TM["observe"]
W = 16


def parent_moves(p):
    """Parent records: j -> (sites paid as a bitmask, successor)."""
    o = lambda k: 0 if k < 0 else (1 if k >= 8 else p[k])
    moves = {}
    for j in range(8):
        nb = j + (1 if o(j) else -1)
        rec = {j} | ({nb} if 0 <= nb < 8 and o(nb) != o(j) else set())
        moves[j] = (sum(1 << r for r in rec), max(rec) + 1)
    return moves


def solve(p, D, ppaid0=0, psucc0=frozenset(), cpool0=None, cpaid0=0, csucc0=frozenset()):
    gp = {j for j in range(9) if int("1110"[(j // 2) % 4]) == j % 2} | {0}
    pm = parent_moves(p)
    words = list(product((0, 1), repeat=W))
    obs = [[OBSERVE(w, j) for j in range(W)] for w in words]

    def child_targets(ppaid):
        return frozenset(2 * q + p[q] for q in range(8) if ppaid >> q & 1) | {0}

    @lru_cache(maxsize=None)
    def fits(pool, ppaid, psucc, cpaid, csucc, depth):
        if pool & (pool - 1) == 0:
            return True
        if depth == 0:
            return False
        celig = child_targets(ppaid) | csucc
        # child queries
        for j in sorted(celig):
            if j >= W or cpaid >> j & 1:
                continue
            groups = {}
            q = pool
            while q:
                lsb = q & -q
                i = lsb.bit_length() - 1
                q ^= lsb
                groups[obs[i][j]] = groups.get(obs[i][j], 0) | lsb
            ok, useful = True, len(groups) > 1
            for (_, _, lo, hi), sub in groups.items():
                np_ = cpaid
                for r in range(lo, hi + 1):
                    np_ |= 1 << r
                ns = csucc | {hi + 1}
                useful |= ns != csucc
                if not fits(sub, ppaid, psucc, np_, ns, depth - 1):
                    ok = False
                    break
            if ok and useful:
                return True
        # parent payments (no information; useful only if they add eligibility)
        pelig = gp | psucc
        for j in sorted(pelig):
            if j >= 8 or ppaid >> j & 1:
                continue
            rmask, s = pm[j]
            nppaid = ppaid | rmask
            if child_targets(nppaid) == child_targets(ppaid) and s in psucc:
                continue
            if fits(pool, nppaid, psucc | {s}, cpaid, csucc, depth - 1):
                return True
        return False

    full = (1 << len(words)) - 1
    ok = fits(full if cpool0 is None else cpool0, ppaid0, frozenset(psucc0), cpaid0, frozenset(csucc0), D)
    fits.cache_clear()
    return ok


if __name__ == "__main__":
    for word in sys.argv[1:] or ["11000001", "11100001"]:
        p = tuple(map(int, word))
        for D in (17, 18):
            t = time.time()
            ok = solve(p, D)
            print(f"parent {word} known: two-level total <= {D} achievable by some reader? {ok}  ({time.time()-t:.0f}s)", flush=True)
