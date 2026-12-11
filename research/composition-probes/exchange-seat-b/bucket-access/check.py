"""Exact extra calls above the two-cheapest-bucket bound with run counts public."""
from collections import defaultdict
from functools import cache
from itertools import product
from pathlib import Path
from runpy import run_path
import sys

oracle = Path(__file__).resolve().parents[2]/'ternary-bucket-reachability/check.py'
prepare = run_path(str(oracle))['prepare']


def decide(first, columns, primary, budget, *, starts=(), defer_seed=False):
    n = len(first)
    partitions = [defaultdict(int) for _ in range(n)]
    masks = {}
    for i, (_, records) in enumerate(columns):
        for x, rec in enumerate(records):
            partitions[x][rec] |= 1 << i
            if rec not in masks:
                low, high, start = rec
                length = high-low
                span = (1 << length)-1
                nxt = high if high<n and first[high]==first[low] else first.index(first[low])
                masks[rec] = (span << low, (span << start) | (1 << nxt))

    @cache
    def solve(pool, eligible, covered, left, bonus):
        if pool.bit_count() <= 1:
            return True
        if left == 0:
            return False
        if bonus:
            for letter in 'abc':
                seed = 1 << first.index(letter)
                if not (eligible|covered) & seed and solve(pool, eligible|seed, covered, left, False):
                    return True
        available = eligible & ~covered
        while available:
            one = available & -available
            available ^= one
            x = one.bit_length()-1
            for rec, group in partitions[x].items():
                reply = pool & group
                if reply:
                    domain, offers = masks[rec]
                    if not solve(reply, eligible|offers, covered|domain, left-1, bonus):
                        break
            else:
                return True
        return False

    eligible = 1 << primary
    for x in starts:
        eligible |= 1 << x
    return solve((1 << len(columns))-1, eligible, 0, budget, defer_seed)


def public_classes(n):
    inputs = defaultdict(list)
    for chars in product('abc',repeat=n):
        if len(set(chars))!=3:
            continue
        last = ''.join(chars)
        data = prepare(last)
        if data is None:
            continue
        first, records, counts, rotations = data
        k = tuple(counts[c] for c in 'abc')
        inputs[first,k].append((last,records))
    return inputs


def census(n):
    inputs = public_classes(n)
    totals = defaultdict(int)
    witness = None
    high = 0
    for (first,k), pool in inputs.items():
        # Distinct L imply distinct marked words at a fixed q (inversion).
        base = sum(k)-max(k)
        for q in range(n):
            extra = 0
            while not decide(first,pool,q,base+extra):
                extra += 1
                assert base+extra <= sum(k)-min(k)
            totals[extra] += 1
            if extra > high:
                high = extra
                witness = (first,k,q,len(pool))
    return sum(map(len,inputs.values()))*n, sum(totals.values()), dict(sorted(totals.items())), witness


if __name__ == '__main__':
    for size in map(int,sys.argv[1:]):
        print(size,*census(size),flush=True)
