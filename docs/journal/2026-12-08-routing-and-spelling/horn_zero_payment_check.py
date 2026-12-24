"""18:01Z: ChatGPT's static zero-payment criterion (least fixed point of the marking rule) against the global free
closure: same verdict, and when the closure stalls its residual rows are the atoms incident to an unmarked boundary."""

import sys, bisect, collections
import os

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rauzy_lane_packet_check import geometry, moves, step
from rauzy_pieces import single_cycle_columns
from connection_spectrum_check import structure
from wake_rule_check import closure_global


def static_marks(b, n):
    D, tc, bc, chain, end_of = structure(b)
    T = {g[1] for g in tc}
    B = {g[1] for g in bc}
    F = sorted(T | B | {0, n})

    def atom_of(y):  # atom [a,c) with a < y < c
        i = bisect.bisect_left(F, y)
        assert F[i] != y
        return (F[i - 1], F[i])

    def nxt(p):
        return F[bisect.bisect_right(F, p)]

    pairs = []
    for s, ch in chain.items():
        if len(ch) >= 2:
            pairs.append((s[1], ch[-1][1], {atom_of(g[1]) for g in ch[1:-1]}))
    marked = (T & B) | {0, n}
    changed = True
    rounds = 0
    while changed:
        changed = False
        new = set()
        for s, t, Be in pairs:
            if s in marked and t in marked:
                continue
            if all(a in marked and c in marked for a, c in Be) and (
                nxt(s) in marked or nxt(t) in marked
            ):
                new |= {s, t}
        if new:
            marked |= new
            changed = True
            rounds += 1
    unmarked = set(F) - marked
    left = set()
    for i in range(len(F) - 1):
        a, c = F[i], F[i + 1]
        if a in unmarked or c in unmarked:
            left |= set(range(a, c))
    return not unmarked, left, rounds, len(pairs)


if __name__ == "__main__":
    agree = agree_rows = tot = 0
    zero = 0
    for col, b in single_cycle_columns(((2, 12), (3, 8), (4, 7))):
        n = len(col)
        ok, left, _, _ = static_marks(b, n)
        g = dict(b)
        closure_global(g)
        rows = {r for x in g.values() for r in range(x.top, x.top + x.width)}
        done = len(g) == 1
        tot += 1
        agree += ok == done
        zero += done
        agree_rows += (left == rows) if not done else True
    print(
        f"{tot} columns: static verdict = closure verdict in {agree}; U_min = 0 in {zero}; "
        f"remaining rows = atoms at unmarked boundaries in {agree_rows}"
    )
