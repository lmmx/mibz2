"""Exercise the one-step circular same-letter address on every marked binary column."""
from itertools import groupby, product


def verify(last):
    n = len(last)
    first = sorted(last)
    split = last.count(0)
    occurrence = [0, split]
    records = [None] * n
    source = runs = 0
    for letter, group in groupby(last):
        size = sum(1 for _ in group)
        start = occurrence[letter]
        occurrence[letter] += size
        records[start:start+size] = [(start, start+size, source)] * size
        source += size
        runs += 1

    for q, letter in enumerate(first):
        low, high = (0, split) if letter == 0 else (split, n)
        recovered = [1-letter] * n
        seen = set()
        address = q
        while address not in seen:
            start, end, source = records[address]
            seen.add(start)
            recovered[source:source+end-start] = [letter] * (end-start)
            address = end if end < high else low
        assert tuple(recovered) == last and len(seen) <= (runs+1)//2


if __name__ == '__main__':
    count = marks = 0
    for n in range(2,15):
        for last in product((0,1), repeat=n):
            if min(last) == max(last):
                continue
            verify(last)
            count += 1
            marks += n
    print(f'{count} binary columns, {marks} marked ranks, through n=14')
