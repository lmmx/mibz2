#!/usr/bin/env python3
"""Closed Open on a tiny block: Open's endpoint induction with the run-width cutoff at 0.

Builds the bzip2-style BWT of a short text (sorted rotations, primary = the original's row),
its runs, and then runs the same elimination as lane_dictionary.hpp / closed_open.cpp:
two lists of nodes (runs, by source row and by destination row) and, at each step, the two
tails compete; the narrower one (the loser) takes the word left+right and moves after the
winner in its list; the winner shrinks. With LIMIT = 0 every run is a node except the primary
row, which is the one gap. When the induction ends, the gap's word plus the primary's letter
is the block. With LIMIT = L > 0 the rows of runs of width <= L stay as gaps and Open must
still wire and walk them; that count is printed for comparison.

Usage: closed_open_tiny.py [TEXT] [LIMIT]
"""

import sys


def bwt(t):
    n = len(t)
    rows = sorted(range(n), key=lambda i: t[i:] + t[:i])
    L = "".join(t[(i - 1) % n] for i in rows)
    return L, rows.index(0)


def runs_of(L):
    """(source row, dest row, width, letter): source = rows in L; dest = rows in F (C[c] + rank)."""
    C, acc = {}, 0
    for c in sorted(set(L)):
        C[c] = acc
        acc += L.count(c)
    seen, out, i = {}, [], 0
    while i < len(L):
        j = i
        while j < len(L) and L[j] == L[i]:
            j += 1
        c = L[i]
        k = seen.get(c, 0)
        out.append((i, C[c] + k, j - i, c))
        seen[c] = k + (j - i)
        i = j
    return out


def closed_open(t, limit, verbose=True):
    L, primary = bwt(t)
    n = len(L)
    runs = runs_of(L)
    nodes = []  # [width, word, src, dst]
    gaps_rows = 0
    for s, d, w, c in runs:
        if w > limit:
            p = primary - s
            parts = [(0, w)] if not (0 <= p < w) else [(0, p), (p + 1, w - p - 1)]
            for a, m in parts:
                if m:
                    nodes.append([m, c, s + a, d + a])
            if 0 <= p < w:
                gaps_rows += 1
        else:
            gaps_rows += w
    ns = len(nodes)
    sides, gapl = [[], []], [[], []]
    for s in (0, 1):
        order = sorted(range(ns), key=lambda i: nodes[i][2 + s])
        at = 0

        def gap(stop):
            nonlocal at
            if stop > at:
                nodes.append([stop - at, "", 0, 0])
                g = len(nodes) - 1
                sides[s].append(g)
                gapl[1 - s].append(g)

        for i in order:
            begin = nodes[i][2 + s]
            gap(begin)
            sides[s].append(i)
            at = begin + nodes[i][0]
        gap(n)
    for s in (0, 1):
        sides[s] = gapl[s] + sides[s]
    steps, rem = 0, n
    while rem:
        x, y = sides[0][-1], sides[1][-1]
        a, b = nodes[x], nodes[y]
        s = 0 if a[0] <= b[0] else 1
        loser, winner = (x, y) if s == 0 else (y, x)
        rem -= nodes[loser][0]
        steps += 1
        word = a[1] + b[1]
        if verbose:
            print(
                f"  step {steps:2}: tails {x}({a[1] or '·'}, w{a[0]}) | {y}({b[1] or '·'}, w{b[0]})"
                f" -> node {loser} takes {word!r}, moves after {winner}"
            )
        nodes[loser][1] = word
        side = sides[s]
        side.remove(loser)
        side.insert(side.index(winner) + 1, loser)
        nodes[winner][0] -= nodes[loser][0]
        if nodes[winner][0] == 0:
            for z in (0, 1):
                sides[z].remove(winner)
    return L, primary, runs, ns, steps, gaps_rows, nodes, sides


if __name__ == "__main__":
    t = sys.argv[1] if len(sys.argv) > 1 else "banana_bandana_banana_"
    lim = int(sys.argv[2]) if len(sys.argv) > 2 else 16
    print(f"text {t!r} (n = {len(t)})")
    L, primary, runs, ns, steps, gaps, nodes, sides = closed_open(t, 0, verbose=False)
    print(
        f"BWT {L!r}, primary row {primary}, {len(runs)} runs: "
        + " ".join(f"{c}x{w}" for (_, _, w, c) in runs)
    )
    print("LIMIT 0 (closed Open):")
    L, primary, runs, ns, steps, gaps, nodes, sides = closed_open(t, 0, verbose=True)
    g = sides[0][0]
    block = nodes[g][1] + L[primary]
    print(
        f"  survivor: gap node {g}, word {nodes[g][1]!r} + primary letter {L[primary]!r}"
        f" = {block!r}: {'equal to the text' if block == t else 'DIFFERENT from the text'}"
    )
    print(f"  {steps} elimination steps, {len(runs)} runs, 0 retained rows, no walk")
    for limit in (1, 2, lim):
        _, _, _, ns2, steps2, gaps2, _, _ = closed_open(t, limit, verbose=False)
        print(
            f"LIMIT {limit}: {steps2} elimination steps + {gaps2} retained rows to wire and walk"
            f" = {steps2 + gaps2} events"
        )
