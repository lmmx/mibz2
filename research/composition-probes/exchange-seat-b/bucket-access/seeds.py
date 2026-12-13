"""Can one extra bucket start remove the entire primary-only access penalty?"""
from collections import Counter
import sys
from check import decide, public_classes


def measure(n):
    counts = Counter()
    witness = {}
    for (first, k), pool in public_classes(n).items():
        starts = tuple(first.index(c) for c in 'abc')
        base = sum(k)-max(k)
        for q in range(n):
            counts['classes'] += 1
            if decide(first,pool,q,base):
                continue
            counts['primary_fails'] += 1
            if any(decide(first,pool,q,base,starts=(seed,)) for seed in starts):
                continue
            counts['static_fails'] += 1
            witness.setdefault('static',(first,k,q,len(pool)))
            if decide(first,pool,q,base,defer_seed=True):
                continue
            counts['deferred_fails'] += 1
            witness.setdefault('deferred',(first,k,q,len(pool)))
            # Two starts for the two cheapest buckets always suffice.
            cheap = sorted(range(3), key=lambda j: k[j])[:2]
            assert decide(first,pool,q,base,starts=tuple(starts[i] for i in cheap))
    print(n, *(counts[key] for key in ('classes','primary_fails','static_fails','deferred_fails')),
          witness, flush=True)


if __name__ == '__main__':
    print('n public_classes primary_fails chosen_extra_start_fails deferred_extra_start_fails witnesses',flush=True)
    for n in map(int,sys.argv[1:]):
        measure(n)
