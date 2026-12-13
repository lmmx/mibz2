"""Adaptive minimax for one tile word (2026-12-12-0020-seat-a-tile-certificate#1).

Seat B's tile model (exchange-seat-b/smart-ltr-tiles/check.py `price_word`): a tile of
width W = 2|parent| starts at a cut (site 0 has orientation 1, the previous tile's last
site has orientation 0, and site 0 is not a translated target). A query at site j discloses
j and its neighbour in j's direction, pays {j} or the double {j, neighbour} when their
orientations differ, and makes max(record)+1 eligible. Initially eligible: the cut and the
translated targets 2p + x_p of the parent pairs p that are paid.

The reader does NOT know the word. Its uncertainty class is every word of width W with
word[0] = 1 and word[W-1] = 0 (the cut structure, with the next tile again starting at a
cut). With the argument `free`, word[0] is also unknown. With `both`, word[0] and word[W-1]
are unknown: a real reader does not know either orientation, so `both` is the fair class.
It still knows sites -1 (already disclosed) and W, which can only help the reader. Outside the tile, site -1 has orientation 0 and site W has orientation 1 (known).
The exact minimax is the fewest queries an adaptive reader needs to identify (hence
disclose) the word in the worst case. Iterative deepening with memoised states
(candidate set, paid sites, successor offers), in the style of Seat C's `exact_3start`.

Compared with Smart LTR's worst case over the same class, Smart LTR's cost on Seat B's
actual word, the clairvoyant cost of that word (Seat A, 00:20), and 3W/4.
"""
import sys
import time
from functools import cache
from itertools import product
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
TILES = run_path(str(PROBES / "exchange-seat-b/smart-ltr-tiles/check.py"))
CERT = run_path(str(PROBES / "exchange-seat-a/tile-certificate/certificate.py"))


FREE_CUT = False  # set by main(): True lets the reader NOT know site 0's orientation


def setup(parent, parent_paid, W):
    targets = {j for j in range(W + 1) if int(parent[(j // 2) % len(parent)]) == j % 2 and (j // 2) % len(parent) in parent_paid}
    assert 0 not in targets
    if FREE_CUT == "both":
        words = list(product((0, 1), repeat=W))
    elif FREE_CUT:
        words = [(*head, 0) for head in product((0, 1), repeat=W - 1)]
    else:
        words = [(1, *mid, 0) for mid in product((0, 1), repeat=W - 2)]
    return targets | {0}, words


def observe(word, j):
    W = len(word)
    o = lambda k: 0 if k < 0 else (1 if k >= W else word[k])
    nb = j + (1 if o(j) else -1)
    rec_hi = max(j, nb) if (0 <= nb < W and o(nb) != o(j)) else j
    rec_lo = min(j, nb) if (0 <= nb < W and o(nb) != o(j)) else j
    return (o(j), o(nb), rec_lo, rec_hi)


def minimax(parent, parent_paid, W):
    base, words = setup(parent, parent_paid, W)
    obs = [[observe(w, j) for j in range(W)] for w in words]
    full = (1 << len(words)) - 1

    @cache
    def fits(pool, paid, succ, depth):
        if pool & (pool - 1) == 0:
            return True
        if depth == 0:
            return False
        elig = (base | set(succ)) - set()
        for j in sorted(elig):
            if j >= W or paid >> j & 1:
                continue
            groups = {}
            p = pool
            while p:
                lsb = p & -p
                i = lsb.bit_length() - 1
                p ^= lsb
                groups.setdefault(obs[i][j], 0)
                groups[obs[i][j]] |= lsb
            ok = True
            useful = len(groups) > 1
            for (oj, onb, lo, hi), sub in groups.items():
                npaid = paid
                for r in range(lo, hi + 1):
                    npaid |= 1 << r
                nsucc = tuple(sorted(set(succ) | {hi + 1}))
                useful |= nsucc != succ
                if not fits(sub, npaid, nsucc, depth - 1):
                    ok = False
                    break
            if ok and useful:
                return True
        return False

    d = 0
    while not fits(full, 0, (), d):
        d += 1
    return d, len(words)


def smart_tile(word, base):
    """Smart LTR inside the tile (price_word's rule), with the boundary conventions above."""
    W = len(word)
    o = lambda k: 0 if k < 0 else (1 if k >= W else word[k])
    eligible, disclosed, paid = set(base), set(), set()
    f = calls = 0
    while f < W:
        if f + 1 < W and f + 1 not in disclosed and f + 1 in eligible and f + 1 not in paid:
            j = f + 1
        elif f in eligible and f not in paid:
            j = f
        else:
            j = f - 1
        assert j in eligible and j not in paid, (word, j)
        nb = j + (1 if o(j) else -1)
        rec = {j} | ({nb} if 0 <= nb < W and o(nb) != o(j) else set())
        paid |= rec
        eligible.add(max(rec) + 1)
        disclosed |= {j, nb}
        calls += 1
        while f in disclosed:
            f += 1
    return calls


def main():
    global FREE_CUT
    FREE_CUT = "both" if "both" in sys.argv[1:] else ("free" in sys.argv[1:])
    print("candidate class:", {"both": "sites 0 and W-1 both UNKNOWN (only site -1 = 0 and site W = 1 known)",
                               True: "site 0 orientation UNKNOWN (word[0] free), last site known 0",
                               False: "site 0 known 1 and last site known 0 (cut structure)"}[FREE_CUT])
    cases = [("1110", {0, 1, 2, 3}, "11000000"), ("11000000", None, "1111110001111000")]
    for parent, paid, actual in cases:
        if paid is None:  # the parent pairs Smart LTR pays on Seat B's 8-site word
            _, _, paid = TILES["price_word"]("11000000", "1110", {0, 1, 2, 3})
        W = 2 * len(parent)
        t = time.time()
        d, n = minimax(parent, paid, W)
        base, words = setup(parent, paid, W)
        smart_worst = max(smart_tile(w, base) for w in words)
        smart_actual = smart_tile(tuple(map(int, actual)), base)
        clair = CERT["clairvoyant"](actual, parent, paid)[0]
        print(f"W={W:2} parent {parent} paid {sorted(paid)}: {n} candidate words")
        print(f"   adaptive minimax {d}   Smart LTR worst {smart_worst}   3W/4 {3*W/4:.1f}"
              f"   | Seat B's word {actual}: Smart LTR {smart_actual}, clairvoyant {clair}   ({time.time()-t:.0f}s)", flush=True)


if __name__ == "__main__":
    main()
