"""Forward fibre evaluation with piece-constant prefixes: an exact reference check.

Rows of one forward sub-piece (an interval inside one run of L, reached from consecutive base
rows) share their whole letter history, so one prefix payload per sub-piece gives every base
row's exact return word and return row. Checked against direct LF traversal on every binary
column up to length 9 and ternary column up to length 6 with every contiguous base interval,
and on random columns. The free monoid (strings) is the general case of any monoid payload.

    python3 fibre_prefix_check.py
"""

import itertools
import random


def bwt_column(text):
    """The BWT column of the cyclic rotations of `text` (ties by index)."""
    n = len(text)
    order = sorted(range(n), key=lambda i: (text[i:] + text[:i], i))
    return [text[(p - 1) % n] for p in order]


def lf_map(col):
    """The stable LF map of column `col`."""
    starts, total = {}, 0
    for c in sorted(set(col)):
        starts[c] = total
        total += col.count(c)
    seen, lf = {}, []
    for c in col:
        lf.append(starts[c] + seen.get(c, 0))
        seen[c] = seen.get(c, 0) + 1
    return lf


def run_ends(col):
    """For each row, the end of the run of equal letters containing it."""
    ends, start = [0] * len(col), 0
    for i in range(1, len(col) + 1):
        if i == len(col) or col[i] != col[start]:
            for j in range(start, i):
                ends[j] = i
            start = i
    return ends


def direct(col, lf, lo, hi):
    """Each base row's return word (text-forward) and return row, by walking LF."""
    out = {}
    for b in range(lo, hi):
        word, x = [], b
        while True:
            word.append(col[x])
            x = lf[x]
            if lo <= x < hi:
                break
        out[b] = ("".join(reversed(word)), x)
    return out


def split_at_base(start, length, lo, hi):
    """Split the row interval at the base's ends; yield (start, end, inside base)."""
    a, end = start, start + length
    while a < end:
        if lo <= a < hi:
            b = min(hi, end)
        elif a < lo:
            b = min(lo, end)
        else:
            b = end
        yield a, b, lo <= a < hi
        a = b


def wavefront(col, lf, lo, hi):
    """Returns ({base row: (return word, return row)}, sub-pieces, floors)."""
    ends = run_ends(col)
    floor = [(lo, hi - lo, lo, "")]
    out, sub, floors = {}, 0, 0
    while floor:
        floors += 1
        buckets = {}
        for start, length, base, prefix in floor:
            i = 0
            while i < length:
                x = start + i
                k = min(ends[x], start + length) - x
                sub += 1
                c, y = col[x], lf[x]
                word = c + prefix
                for a, b, inside in split_at_base(y, k, lo, hi):
                    first = base + i + (a - y)
                    if inside:
                        for j in range(b - a):
                            out[first + j] = (word, a + j)
                    else:
                        buckets.setdefault(c, []).append((a, b - a, first, word))
                i += k
        floor = [p for c in sorted(buckets) for p in buckets[c]]
        for p, q in itertools.pairwise(floor):
            assert p[0] + p[1] <= q[0], "a floor left row order"
    return out, sub, floors


def main():
    """Run the exhaustive and random checks."""
    cases = mismatches = 0
    columns = [("ab", n) for n in range(1, 10)] + [("abc", n) for n in range(1, 7)]
    for alphabet, n in columns:
        for letters in itertools.product(alphabet, repeat=n):
            col = bwt_column("".join(letters))
            lf = lf_map(col)
            for lo in range(n):
                for hi in range(lo + 1, n + 1):
                    cases += 1
                    mismatches += wavefront(col, lf, lo, hi)[0] != direct(col, lf, lo, hi)
    rng = random.Random(1)
    for _ in range(2000):
        n = rng.randint(10, 300)
        col = bwt_column("".join(rng.choice('ab"0{}:,xyz') for _ in range(n)))
        lf = lf_map(col)
        lo = rng.randrange(n)
        hi = rng.randint(lo + 1, n)
        cases += 1
        mismatches += wavefront(col, lf, lo, hi)[0] != direct(col, lf, lo, hi)
    print(f"cases {cases} mismatches {mismatches}")


if __name__ == "__main__":
    main()
