"""17:01Z: admitting left-handed moves (deleting a flush-left atom, the mirror image of a corner move) keeps the floor
r_2 - 1 and changes the exact U_min only slightly; census of nested tiles met along random schedules by position
inside the containing tile."""

import collections, os, random, sys
from functools import lru_cache

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rauzy_lane_packet_check import geometry, moves, step, Band
from rauzy_pieces import pieces, single_cycle_columns


def mirror(b, N):
    return {i: Band(N - (x.top + x.width), N - (x.bottom + x.width), x.width) for i, x in b.items()}


def apply(b, N, mv):
    side, m = mv
    if side == "R":
        c = dict(b)
        step(c, m)
        return c
    c = mirror(b, N)
    step(c, m)
    return mirror(c, N)


def opt(b, N, two):
    key = lambda bb: tuple(sorted((i, (v.top, v.bottom, v.width)) for i, v in bb.items()))

    @lru_cache(None)
    def go(state):
        bb = {i: Band(*v) for i, v in state}
        ms = [("R", m) for m in moves(bb)] + (
            [("L", m) for m in moves(mirror(bb, N))] if two else []
        )
        if not ms:
            return 0
        return 1 + min(go(key(apply(bb, N, mv))) for mv in ms)

    return go(key(b))


def nested(b):
    out = []
    tops = [(x.top, x.top + x.width, i) for i, x in b.items()]
    bots = [(x.bottom, x.bottom + x.width, i) for i, x in b.items()]
    for j, y in b.items():
        for s, e, i in tops:
            if s <= y.bottom and y.bottom + y.width <= e and i != j:
                out.append(
                    "flush-right"
                    if y.bottom + y.width == e
                    else ("flush-left" if y.bottom == s else "inside")
                )
    for i, x in b.items():
        for s, e, j in bots:
            if s <= x.top and x.top + x.width <= e and i != j:
                out.append(
                    "flush-right"
                    if x.top + x.width == e
                    else ("flush-left" if x.top == s else "inside")
                )
    return out


if __name__ == "__main__":
    tot = collections.Counter()
    N = better = 0
    for col, b in single_cycle_columns(((2, 11), (3, 7))):
        r2 = pieces(col, 2)
        s1 = opt(b, len(col), False)
        s2 = opt(b, len(col), True)
        assert s2 >= r2 - 1
        N += 1
        tot["right"] += s1 - (r2 - 1)
        tot["two"] += s2 - (r2 - 1)
        better += s2 < s1
    print(
        f"{N} columns: total U_min right-handed {tot['right']}, two-handed {tot['two']}; strictly better in {better}"
    )
    rng = random.Random(11)
    C = collections.Counter()
    for col, b in single_cycle_columns(((2, 12), (3, 8), (4, 7))):
        bb = dict(b)
        while True:
            C.update(nested(bb))
            ms = moves(bb)
            if not ms:
                break
            step(bb, rng.choice(ms))
    t = sum(C.values())
    print("nested tiles:", {k: f"{v} ({100 * v / t:.1f}%)" for k, v in sorted(C.items())})
