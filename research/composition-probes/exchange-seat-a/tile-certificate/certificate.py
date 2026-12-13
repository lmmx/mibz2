"""Clairvoyant minimum a-calls to disclose one tile word (2026-12-11-2250-seat-a-optimum-departures#1).

Uses Seat B's tile model exactly (exchange-seat-b/smart-ltr-tiles/check.py, `price_word`):
between two equal cuts, a query of site j discloses j and its neighbour in j's direction,
pays the record {j} or the double {j, neighbour} when their orientations differ, and makes
the record's same-letter successor max(record)+1 eligible. Initially eligible: the cut, and
every translated target 2p + x_p offered by a paid parent pair p.

Here the reader is CLAIRVOYANT (it knows the word) and the parent is MAXIMAL: every parent
pair counts as paid, so every translated target is offered. Offers only add eligibility, so
this is a lower bound, within this a-record model, on any reader's calls for the word,
whatever the parent level paid. Breadth-first search over (disclosed, paid) states.

Compared with Smart LTR's word costs 6, 12, 25 (Seat B, 19:28), with both the maximal
parent and the parent mask that Smart LTR actually leaves.
"""
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
TILES = run_path(str(PROBES / "exchange-seat-b/smart-ltr-tiles/check.py"))
PREFIX, WORDS = TILES["PREFIX"], TILES["WORDS"]


def clairvoyant(word, parent, parent_paid):
    width = len(word)

    def orientation(j):
        return int(word[j % width])

    def is_target(j):
        return int(parent[(j // 2) % len(parent)]) == j % 2

    cut = next(j for j in range(width)
               if orientation(j - 1) == 0 and orientation(j) == 1 and not is_target(j))
    end = cut + width
    base = {j for j in range(cut, end + 1) if is_target(j) and (j // 2) % len(parent) in parent_paid}
    base.add(cut)
    full = (1 << width) - 1
    moves = {}
    for j in range(cut, end):
        nb = j + (1 if orientation(j) else -1)
        if not cut <= nb < end:
            continue
        rec = {j} | ({nb} if orientation(nb) != orientation(j) else set())
        rmask = sum(1 << (r - cut) for r in rec)
        dmask = (1 << (j - cut)) | (1 << (nb - cut))
        moves[j] = (rmask, dmask, max(rec) + 1)

    def eligible(paid_succ):
        return base | paid_succ

    frontier = {(0, 0, frozenset())}
    seen = set(frontier)
    depth = 0
    while True:
        if any(d == full for d, _, _ in frontier):
            return depth, cut
        nxt = set()
        for disclosed, paid, succ in frontier:
            for j in eligible(succ):
                if j not in moves:
                    continue
                rmask, dmask, s = moves[j]
                if paid & rmask:
                    continue
                if not dmask & ~disclosed and s in succ:
                    continue  # discloses nothing new and offers nothing new
                state = (disclosed | dmask, paid | rmask, succ | {s})
                if state not in seen:
                    seen.add(state)
                    nxt.add(state)
        frontier = nxt
        depth += 1


def main():
    parent = PREFIX
    smart_paid = set(range(len(parent)))
    smart_costs = (6, 12, 25)
    print("word (width)                         Smart LTR   clairvoyant, Smart's parent   clairvoyant, maximal parent")
    for word, sc in zip(WORDS, smart_costs):
        cut, queries, paid_next = TILES["price_word"](word, parent, smart_paid)
        assert len(queries) == sc
        c_smart, _ = clairvoyant(word, parent, smart_paid)
        c_max, _ = clairvoyant(word, parent, set(range(len(parent))))
        print(f"{word:34} ({len(word):2})  {sc:9}   {c_smart:27}   {c_max:27}", flush=True)
        parent, smart_paid = word, paid_next
    c = clairvoyant(PREFIX * 4, PREFIX * 2, set(range(8)))
    print(f"prefix 1110 x4 (16) with maximal parent: clairvoyant {c[0]} (Smart LTR: 12, i.e. 3 per 4 sites)")


if __name__ == "__main__":
    main()
