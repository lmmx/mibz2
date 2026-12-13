"""One-c columns ending in a (z = a), primary in b. After the reader enumerates b, is the last a record
(F range [n_a - len, n_a), whose image reaches the sentinel rank n-1) already eligible? If not, what is
the shortest oracle path (calls) from the eligible set to the c record? Usage: python3 -B probe.py N ..."""
import sys
from collections import Counter
from itertools import product
from pathlib import Path
here = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(here / 'singleton-c'))
from census import bwt, runs, prepare


def offers(first, rec):
    lo, hi, t = rec
    n = len(first)
    succ = hi if hi < n and first[hi] == first[lo] else first.index(first[lo])
    return {succ, *range(t, t + hi - lo)}


if __name__ == '__main__':
    for n in map(int, sys.argv[1:]):
        stats = Counter()
        for bits in product('ab', repeat=n - 1):
            if bits[-1] != 'a' or 'b' not in bits:
                continue
            last = bwt(''.join(bits) + 'c')
            assert last[-1] == 'a'
            first, recs, _, _ = prepare(last)
            na = first.count('a')
            ln = n - len(last.rstrip('a'))
            elig, cov = set(), set()
            for x in range(na, n - 1):
                if recs[x] not in cov:
                    cov.add(recs[x]); elig |= offers(first, recs[x])
            covered = {x for x in range(na, n - 1)}
            direct = any(x in elig for x in range(na - ln, na))
            # BFS over records from current eligible set to the c record
            dist, frontier, seen = 0, {recs[x] for x in elig - covered}, set(cov)
            while recs[n - 1] not in frontier:
                dist += 1
                nxt = set()
                for r in frontier:
                    seen.add(r)
                    nxt |= {recs[y] for y in offers(first, r)} - seen
                frontier = nxt
            stats['direct' if direct else 'not direct'] += 1
            stats[f'path {dist + 1}'] += 1
        print(n, dict(sorted(stats.items())), flush=True)
