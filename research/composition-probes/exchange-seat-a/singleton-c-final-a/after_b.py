"""Open single-c case (L ends in a, primary in b). Fix the strategy 'enumerate the b bucket first'.
After it, every candidate in the public class with the same b records remains. D = exact minimax of the
further calls (Seat B's `decide`, starting from every rank the b records offer; re-reading b is useless).
Reports the strategy's excess k_b + D - (1 + min(k_a, k_b)) by D and by k_b - k_a.
Usage: python3 -B after_b.py N ..."""
import sys
from collections import Counter, defaultdict
from itertools import product
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'singleton-c'))
from census import bwt, runs, prepare, decide
from probe import offers

for n in map(int, sys.argv[1:]):
    classes = defaultdict(list)
    for bits in product('ab', repeat=n - 1):
        if 'a' not in bits or 'b' not in bits:
            continue
        last = bwt(''.join(bits) + 'c')
        classes[''.join(sorted(last)), runs(last)].append((last, prepare(last)[1]))
    byD, byex, worst = Counter(), Counter(), (-9, None)
    for (first, K), pool in classes.items():
        na = first.count('a')
        groups = defaultdict(list)
        for L, rec in pool:
            if L[-1] == 'a':
                groups[tuple(i for i, ch in enumerate(L) if ch == 'b')].append((L, rec))
        for bpos, cands in groups.items():
            rec0 = cands[0][1]
            elig = set()
            for x in range(na, n - 1):
                elig |= offers(first, rec0[x])
            elig -= set(range(na, n - 1))
            D = 0
            if len(cands) > 1:
                start = min(elig)
                while not decide(first, cands, start, D, starts=tuple(elig)):
                    D += 1
            m = min(K[0], K[1])
            ex = K[1] + D - (1 + m)
            byD[D] += 1; byex[(K[1] - K[0], ex)] += 1
            if ex > worst[0]:
                worst = (ex, (first, K, cands[0][0], len(cands), D))
    print(n, 'b-position groups by D', dict(sorted(byD.items())),
          '| (k_b-k_a, strategy excess)', dict(sorted(byex.items())), '| worst', worst, flush=True)
