"""Independent dense falsifiers; run from this directory or by absolute path."""
from dataclasses import asdict
import hashlib
import json
from pathlib import Path
import random

from union import Band, Work, construct


def intervals_of(rows, n):
    out = []
    for x in range(n):
        if x in rows:
            if out and out[-1][1] == x:
                out[-1] = (out[-1][0], x + 1)
            else:
                out.append((x, x + 1))
    return tuple(out)


def dense(n, d, anchors):
    expected = []
    for x in sorted(anchors):
        y, k = (x + d) % n, 1
        while y not in anchors:
            y, k = (y + d) % n, k + 1
            assert k <= n
        b = Band(x, x + 1, y - x, k)
        if expected and expected[-1].hi == x and (expected[-1].shift, expected[-1].steps) == (b.shift, b.steps):
            old = expected[-1]
            expected[-1] = Band(old.lo, x + 1, b.shift, k)
        else:
            expected.append(b)
    return tuple(expected)


def dense_entry(n, d, anchors, row):
    for k in range(n + 1):
        if row in anchors:
            return row, k
        row = (row + d) % n
    return None


def verify(n, d, anchors, word, counters):
    ivals = intervals_of(anchors, n)
    p = construct(n, d, ivals, word)
    assert p.bands == dense(n, d, anchors), (n, d, ivals, p.bands)
    seen = []
    for b in p.bands:
        seen.extend(range(b.lo + b.shift, b.hi + b.shift))
    assert sorted(seen) == sorted(anchors)
    for row in range(n):
        assert p.entry(row) == dense_entry(n, d, anchors, row)
        counters['entries'] += 1
    for row in sorted(anchors):
        k = p.lookup(row).steps
        for steps in sorted({0, 1, k - 1, k, k + 1, 2 * n + 3}):
            final = row
            output = bytearray()
            for _ in range(steps):
                output.extend(word)
                final = (final + d) % n
            assert p.walk(row, steps) == (final, bytes(output))
            counters['consumers'] += 1
    counters['cases'] += 1
    return p


def main():
    counters = dict(cases=0, entries=0, consumers=0)
    witness = None
    maxima = {}
    for n in range(1, 9):
        for d in range(n):
            for mask in range(1, 1 << n):
                rows = {x for x in range(n) if mask >> x & 1}
                word = (b'', b'x', b'ab')[mask % 3]
                p = verify(n, d, rows, word, counters)
                j, k = len(p.intervals), len(p.bands)
                maxima[j] = max(maxima.get(j, 0), k)
                if k > 3 and witness is None:
                    witness = dict(n=n, d=d, intervals=p.intervals,
                                   bands=[asdict(b) for b in p.bands])
    exhaustive = dict(counters)
    rng = random.Random(230037)
    for _ in range(500):
        n = rng.randrange(1, 101)
        rows = {x for x in range(n) if rng.randrange(4) == 0} or {0}
        verify(n, rng.randrange(n), rows, b'xy', counters)
    huge = []
    g = 1 << 57
    for n0, d0, rows in [(12, 1, {0, 1, 4, 5, 6, 10}),
                         (12, 5, {0, 1, 4, 5, 6, 10}),
                         (12, 4, {0, 1, 4, 5, 10}),
                         (7, 0, {0, 2, 3, 5})]:
        intervals = tuple((lo*g, hi*g) for lo, hi in intervals_of(rows, n0))
        w = Work()
        p = construct(n0*g, d0*g, intervals, b'ab', w)
        expected = tuple(Band(b.lo*g, b.hi*g, b.shift*g, b.steps)
                         for b in dense(n0, d0, rows))
        assert p.bands == expected
        # Uniform fibers: p(g*x+r)=g*p0(x)+r, and union membership depends on x.
        for row in range(n0):
            for r in (0, 1, g-1):
                base = dense_entry(n0, d0, rows, row)
                expect = None if base is None else (base[0]*g+r, base[1])
                assert p.entry(row*g+r) == expect
        huge.append(dict(n=p.n, d=p.d, intervals=p.intervals,
                         bands=[asdict(b) for b in p.bands], work=asdict(w)))
    # Fixed J, long returns: no materialized base orbit or word.
    n = 1 << 60
    w = Work()
    p = construct(n, 1, [(0, 1), (n//2, n//2+1)], b'', w)
    assert p.bands == (Band(0, 1, n//2, n//2),
                       Band(n//2, n//2+1, -n//2, n//2))
    huge.append(dict(n=n, d=1, intervals=p.intervals,
                     bands=[asdict(b) for b in p.bands], work=asdict(w)))
    invalid = [(0,0,[(0,1)]), (4,4,[(0,1)]), (4,-1,[(0,1)]),
               (True,0,[(0,1)]), (4,0,[]), (4,0,[(0,0)]),
               (4,0,[(0,5)]), (4,0,[(-1,2)]), (4,0,[(0,2),(1,3)]),
               (4,0,[(0,2),(2,3)]), (4,0,[(2,3),(0,1)]),
               (4,0,[(False,1)]), (4,0,[(0,1,2)]), (4,0,'x'),
               (4,0,[(0,1)],'x')]
    for args in invalid:
        try:
            construct(*args)
        except ValueError:
            pass
        else:
            raise AssertionError(('invalid accepted', args))
    p = construct(5, 2, [(1,2),(3,4)])
    invalid_queries = [lambda: p.lookup(2), lambda: p.lookup(5),
                       lambda: p.entry(-1), lambda: p.entry(5),
                       lambda: p.walk(1,-1), lambda: p.walk(2,0)]
    for f in invalid_queries:
        try:
            f()
        except ValueError:
            pass
        else:
            raise AssertionError('invalid query accepted')
    assert witness is not None
    digest = hashlib.sha256(Path(__file__).with_name('union.py').read_bytes()).hexdigest()
    print(json.dumps(dict(exhaustive=exhaustive, total=counters, seeded=500,
                         max_bands_by_components=maxima, first_over_three=witness,
                         huge=huge, malformed=len(invalid)+len(invalid_queries),
                         implementation_sha256=digest, failures=0), indent=2, sort_keys=True))


if __name__ == '__main__':
    main()
