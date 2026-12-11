"""Largest primary-seeded pair excess for ternary columns with public run counts (Seat B, 01:50).

Model and record reader as Seat B's bucket-access/witness.py (one-step record (l,u,t) offers the
target interval and the same-letter next-run start). Two columns of one public class (first column,
run counts per letter, primary q) are indistinguishable after c calls iff their records agree at
every address a reader can reach within c calls; since reachability is itself read from the records,
that is the 'view' of depth c, computed per column. Pair distance = 1 + the largest c with equal
views. Excess = distance - (sum of the two cheapest run counts). Distinct columns at fixed q decode
to distinct marked words (inversion), so any two columns in a group form a valid pair.
Usage: python3 -B search.py N A_COUNT [A_COUNT...]
"""
import sys
from collections import defaultdict
from itertools import combinations
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'ternary-bucket-reachability'))
from check import prepare


def views(first, rec, q, depth):
    """view[c] = frozenset of (addr, record) for addresses reachable within c calls."""
    n = len(first)
    seen, frontier, acc, out = {q}, [q], [], []
    for _ in range(depth):
        nxt = []
        for x in frontier:
            acc.append((x, rec[x]))
            lo, hi, t = rec[x]
            succ = hi if hi < n and first[hi] == first[lo] else first.index(first[lo])
            for y in (succ, *range(t, t + hi - lo)):
                if y not in seen:
                    seen.add(y); nxt.append(y)
        out.append(hash(tuple(sorted(acc))))
        frontier = nxt
        if not frontier:
            break
    while len(out) < depth:
        out.append(out[-1])
    return out


def main():
    n = int(sys.argv[1])
    best = (0, None)
    for acount in map(int, sys.argv[2:]):
        for bcount in range(1, n - acount):
            ccount = n - acount - bcount
            if ccount < 1:
                continue
            first = 'a' * acount + 'b' * bcount + 'c' * ccount
            groups = defaultdict(list)
            for apos in combinations(range(n), acount):
                rest = [x for x in range(n) if x not in apos]
                for cpos in combinations(rest, ccount):
                    s = set(cpos)
                    last = ''.join('a' if x in apos else 'c' if x in s else 'b' for x in range(n))
                    data = prepare(last)
                    if data is None:
                        continue
                    f, rec, counts, _ = data
                    assert f == first
                    groups[tuple(counts[z] for z in 'abc')].append((last, rec))
            for k, cols in groups.items():
                if len(cols) < 2:
                    continue
                base = sum(k) - max(k)
                for q in range(n):
                    vs = [views(first, rec, q, n) for _, rec in cols]
                    # largest c with two columns sharing a view
                    for c in range(n, 0, -1):
                        seen = {}
                        hit = None
                        for i, v in enumerate(vs):
                            if v[c - 1] in seen:
                                hit = (seen[v[c - 1]], i); break
                            seen[v[c - 1]] = i
                        if hit:
                            ex = c + 1 - base
                            if ex > best[0]:
                                i, j = hit
                                best = (ex, (first, k, q, cols[i][0], cols[j][0], c + 1, base))
                                print('excess', ex, best[1], flush=True)
                            break
    print('n', n, 'best', best)


if __name__ == '__main__':
    main()
