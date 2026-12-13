"""Exact minimax vs Smart LTR on 16-site windows of Seat B's 32-site top word
(2026-12-12-0050-seat-a-tile-minimax#1).

The fair 32-site class (2^32 words) is too large to solve exactly. This solves sub-classes:
every word equal to Seat B's top word 11000001100111100011000000011100 outside a K-site
window and free inside it (2^K words; K = 12 by default, set by WINDOW), in the 00:50 tile model with the parent
1111110001111000 and the parent pairs Smart LTR pays. A sub-class gives the reader extra
knowledge, so its minimax is at most the full minimax. Comparing it with Smart LTR's worst
on the same sub-class shows whether Smart LTR is optimal there, i.e. whether any adaptive
reader could save calls on that part of the word.
"""
import sys
import time
from functools import cache
from itertools import product
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
TM = run_path(str(PROBES / "exchange-seat-a/tile-minimax/tile_minimax.py"))
TILES = TM["TILES"]
TOP = "11000001100111100011000000011100"
PARENT = "1111110001111000"


def parent_paid():
    _, _, p8 = TILES["price_word"]("11000000", "1110", {0, 1, 2, 3})
    _, _, p16 = TILES["price_word"](PARENT, "11000000", p8)
    return p16


def solve(words, base, W):
    """Exact minimax value V(pool, paid, succ) = 0 if the pool is one word, else
    min over eligible unpaid useful queries of 1 + max over observation groups. Memoised."""
    import sys as _s
    _s.setrecursionlimit(10000)
    obs = [[TM["observe"](w, j) for j in range(W)] for w in words]
    memo = {}

    def V(pool, paid, succ, bound):
        """Exact value if < bound, else returns >= bound (alpha cut)."""
        if pool & (pool - 1) == 0:
            return 0
        key = (pool, paid, succ)
        if key in memo:
            v, exact = memo[key]
            if exact or v >= bound:
                return v
        best = bound
        for j in sorted(base | set(succ)):
            if j >= W or paid >> j & 1:
                continue
            groups = {}
            p = pool
            while p:
                lsb = p & -p
                i = lsb.bit_length() - 1
                p ^= lsb
                groups[obs[i][j]] = groups.get(obs[i][j], 0) | lsb
            kids = []
            useful = len(groups) > 1
            for (_, _, lo, hi), sub in groups.items():
                np_ = paid
                for r in range(lo, hi + 1):
                    np_ |= 1 << r
                ns = tuple(sorted(set(succ) | {hi + 1}))
                useful |= ns != succ
                kids.append((sub.bit_count(), sub, np_, ns))
            if not useful:
                continue
            kids.sort(reverse=True)
            worst = 0
            for _, sub, np_, ns in kids:
                worst = max(worst, V(sub, np_, ns, best - 1))
                if worst + 1 >= best:
                    break
            if worst + 1 < best:
                best = worst + 1
        memo[key] = (best, best < bound)
        return best

    return V((1 << len(words)) - 1, 0, (), 10 ** 6)


def main():
    W = 32
    paid = parent_paid()
    targets = {j for j in range(W + 1) if int(PARENT[(j // 2) % 16]) == j % 2 and (j // 2) % 16 in paid}
    base = targets | {0}
    top = tuple(map(int, TOP))
    print(f"parent {PARENT}, paid pairs {sorted(paid)}; initially eligible {sorted(base)}")
    print(f"Seat B's word: Smart LTR {TM['smart_tile'](top, base)} calls")
    print("free window   words   minimax   Smart LTR worst   Smart LTR on B's word")
    K = int(__import__("os").environ.get("WINDOW", "12"))
    for lo in [int(x) for x in sys.argv[1:]] or [20, 10, 0]:
        t = time.time()
        words = [top[:lo] + mid + top[lo + K:] for mid in product((0, 1), repeat=K)]
        d = solve(words, base, W)
        sw = max(TM["smart_tile"](w, base) for w in words)
        print(f"[{lo:2},{lo+K:2})     {len(words)}   {d:7}   {sw:15}   {TM['smart_tile'](top, base):5}   ({time.time()-t:.0f}s)", flush=True)


if __name__ == "__main__":
    main()
