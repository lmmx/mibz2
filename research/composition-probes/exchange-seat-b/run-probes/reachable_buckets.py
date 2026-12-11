"""Verify the reachable-bucket upper bound using the ternary witness's oracle."""
from itertools import product
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "ternary-bucket-reachability"))
from check import prepare


def recover(first, records, q):
    letters = set(first)
    eligible = {q}
    complete = set()
    covered = set()
    last = [None] * len(first)
    paid = 0
    while len(complete) + 1 < len(letters):
        x = min(i for i in eligible if first[i] not in complete)
        c = first[x]
        while x not in covered:
            lo, hi, t = records[x]
            paid += 1
            width = hi - lo
            last[t:t+width] = [c] * width
            covered.update(range(lo, hi))
            eligible.update(range(t, t+width))
            x = hi if hi < len(first) and first[hi] == c else first.index(c)
            eligible.add(x)
        complete.add(c)
    omitted, = letters - complete
    return ''.join(omitted if c is None else c for c in last), paid, omitted


def main():
    tested = 0
    worst = 0
    for n in range(3, 9):
        for chars in product('abc', repeat=n):
            if len(set(chars)) != 3:
                continue
            last = ''.join(chars)
            result = prepare(last)
            if result is None:
                continue
            first, records, counts, rotations = result
            r = sum(counts.values())
            for q in rotations:
                actual, paid, omitted = recover(first, records, q)
                assert actual == last and paid == r-counts[omitted]
                assert paid <= r-min(counts.values())
                tested += 1
                worst += paid == r-min(counts.values())
    print(f'{tested} marked columns, all exact; reachable enumeration attained its bound on {worst}')
    for last in ('bbcaab', 'bbcbaa'):
        first, records, _, _ = prepare(last)
        actual, paid, omitted = recover(first, records, 5)
        assert actual == last and paid == 3
        print(f'{last}: {paid} calls, omitted {omitted}')


if __name__ == '__main__':
    main()
