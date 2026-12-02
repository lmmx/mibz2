#!/usr/bin/env python3
"""Exact interval-map composition and absorbing first-return falsifier."""

import bisect
import itertools
import json
from pathlib import Path
import random
import runpy

# Reuse the established exact word DAG and band record; the permutation-only
# validator/composer is deliberately not used for maps with overlapping images.
REFERENCE = Path(__file__).resolve().parents[1] / 'labelled-band-composition/check.py'
prior = runpy.run_path(str(REFERENCE))
Band, Words = prior['Band'], prior['Words']


def validate(bands, n, words):
    if n < 1 or not bands:
        raise ValueError('nonempty domain required')
    end = 0
    for b in bands:
        if b.lo != end or not b.lo < b.hi <= n:
            raise ValueError('invalid source cover')
        if not 0 <= b.lo + b.delta < b.hi + b.delta <= n:
            raise ValueError('image outside domain')
        if not 0 <= b.word < len(words.nodes):
            raise ValueError('invalid word ID')
        end = b.hi
    if end != n:
        raise ValueError('incomplete cover')


def compose(first, second, n, words):
    """Compose arbitrary total interval translations; never enumerate rows."""
    validate(first, n, words)
    validate(second, n, words)
    ends = [b.hi for b in second]
    out = []
    for b in first:
        cursor, stop = b.lo + b.delta, b.hi + b.delta
        j = bisect.bisect_right(ends, cursor)
        while cursor < stop:
            q = second[j]
            end = min(stop, q.hi)
            out.append(Band(cursor - b.delta, end - b.delta,
                            b.delta + q.delta, words.concat(b.word, q.word)))
            cursor = end
            j += 1
    return out


def coalesce(bands):
    """Equal DAG IDs suffice to merge; unequal IDs need not mean unequal words."""
    result = []
    for b in bands:
        if result and result[-1].delta == b.delta and result[-1].word == b.word:
            a = result.pop()
            result.append(Band(a.lo, b.hi, b.delta, b.word))
        else:
            result.append(b)
    return result


def from_rows(mapping, labels, words):
    return coalesce([Band(x, x + 1, y - x, words.intern(labels[x]))
                     for x, y in enumerate(mapping)])


def absorb(bands, anchors, n, words):
    """Freeze sorted anchor components using only interval intersections."""
    validate(bands, n, words)
    if not anchors:
        raise ValueError('nonempty anchor set required')
    previous = -1
    for lo, hi in anchors:
        if not 0 <= lo < hi <= n or lo <= previous:
            raise ValueError('anchors must be maximal disjoint ordered intervals')
        previous = hi
    cuts = sorted({0, n, *(x for interval in anchors for x in interval)})
    anchor_starts = [lo for lo, hi in anchors]
    out = []
    for b in bands:
        points = [b.lo] + cuts[bisect.bisect_right(cuts, b.lo):
                               bisect.bisect_left(cuts, b.hi)] + [b.hi]
        for lo, hi in zip(points, points[1:]):
            k = bisect.bisect_right(anchor_starts, lo) - 1
            frozen = k >= 0 and lo < anchors[k][1]
            out.append(Band(lo, hi, 0 if frozen else b.delta, 0 if frozen else b.word))
    return coalesce(out)


def first_returns(bands, anchors, n, words):
    """Band-only first returns on A; disconnected cycles are never queried.

    Preserve all output words; do not equate arrival at an anchor with emitting
    one original cycle. A decoder must still supply its marked start and length.
    """
    prior['validate'](bands, n, words)  # The starting map really must be bijective.
    power, horizon = absorb(bands, anchors, n, words), 1
    while horizon < n:
        power = coalesce(compose(power, power, n, words))
        horizon *= 2
    full = compose(bands, power, n, words)
    # Restrict the source to A with a monotone interval sweep.
    out, j = [], 0
    for lo, hi in anchors:
        while full[j].hi <= lo:
            j += 1
        while full[j].lo < hi:
            b = full[j]
            out.append(Band(max(lo, b.lo), min(hi, b.hi), b.delta, b.word))
            if b.hi >= hi:
                break
            j += 1
    return out


def components(points):
    out = []
    for x in sorted(points):
        if out and out[-1][1] == x:
            out[-1] = (out[-1][0], x + 1)
        else:
            out.append((x, x + 1))
    return out


def rotation_witness():
    """A one-anchor final return is compact while absorbing intermediates grow."""
    checked = 0
    for n in range(2, 65):
        w = Words()
        p = from_rows([(x + 1) % n for x in range(n)], [b'a'] * n, w)
        g = absorb(p, [(0, 1)], n, w)
        power = g
        for k in range(1, 2 * n + 1):
            assert len(power) == min(n, k + 2)
            power = coalesce(compose(power, g, n, w))
            checked += 1
        out = first_returns(p, [(0, 1)], n, w)
        assert len(out) == 1 and rows(out, w) == [(0, b'a' * n)]
    return {'rotation_powers': checked, 'final_returns': 63, 'failures': 0,
            'n64_k32_bands': 34, 'n64_k64_bands': 64, 'n64_final_bands': 1}


def rows(bands, words):
    return [(x + b.delta, words.expand(b.word))
            for b in bands for x in range(b.lo, b.hi)]


def audit(first, second, n, words):
    out = compose(first, second, n, words)
    f, g = rows(first, words), rows(second, words)
    assert rows(out, words) == [(g[y][0], u + g[y][1]) for y, u in f]
    multiplicities = [sum(b.lo + b.delta < q.lo < b.hi + b.delta for b in first)
                      for q in second[1:]]
    assert len(out) == len(first) + sum(multiplicities)
    assert len(out) <= min(n, len(first) * len(second))
    return out, multiplicities


def oracle(p, labels, anchors, start, force_edge=False):
    x, output, steps = start, b'', 0
    if not force_edge and x in anchors:
        return x, output, steps
    while steps < len(p):
        output += labels[x]
        x = p[x]
        steps += 1
        if x in anchors:
            return x, output, steps
    return None


def absorbing_case(p, anchors, labels, summary):
    n, words = len(p), Words()
    g = from_rows([x if x in anchors else p[x] for x in range(n)],
                  [b'' if x in anchors else labels[x] for x in range(n)], words)
    original = from_rows(p, labels, words)
    assert absorb(original, components(anchors), n, words) == g
    power, steps = g, 1
    while steps < n:
        raw, mult = audit(power, power, n, words)
        summary['absorbing_squares'] += 1
        if any(v > 1 for v in mult):
            summary['absorbing_violations'].append({'p': list(p), 'A': sorted(anchors),
                                                   'steps': steps, 'multiplicity': mult})
        power = coalesce(raw)
        steps *= 2
    actual = rows(power, words)
    for x in range(n):
        expected = oracle(p, labels, anchors, x)
        if expected is None:
            assert actual[x][0] not in anchors
            summary['unreachable_starts'] += 1
        else:
            assert actual[x] == expected[:2]
            summary['stopped_starts'] += 1
    for x in anchors:
        expected = oracle(p, labels, anchors, x, force_edge=True)
        end, tail = actual[p[x]]
        assert (end, labels[x] + tail) == expected[:2]
        summary['anchor_returns'] += 1
    assert len({oracle(p, labels, anchors, x, True)[0] for x in anchors}) == len(anchors)
    # Test the reusable band-only entry point separately from the dense oracle.
    returned = first_returns(original, components(anchors), n, words)
    assert rows(returned, words) == [oracle(p, labels, anchors, x, True)[:2]
                                    for x in sorted(anchors)]


def main():
    s = {'general_pairs': 0, 'absorbing_squares': 0, 'anchor_returns': 0,
         'stopped_starts': 0, 'unreachable_starts': 0, 'absorbing_violations': []}
    counterexample = None
    for n in range(1, 4):
        for f in itertools.product(range(n), repeat=n):
            for g in itertools.product(range(n), repeat=n):
                for lab in itertools.product((b'a', b'b'), repeat=n):
                    w = Words()
                    a, b = from_rows(f, lab, w), from_rows(g, lab, w)
                    raw, mult = audit(a, b, n, w)
                    s['general_pairs'] += 1
                    if len(raw) > len(a) + len(b) - 1 and counterexample is None:
                        counterexample = {'f': f, 'g': g, 'labels': [x.decode() for x in lab],
                                          'Bf': len(a), 'Bg': len(b), 'Bout': len(raw),
                                          'multiplicity': mult}
    s['general_counterexample_through_n3'] = counterexample
    # Explicit overlapping two-interval images cut in the interior by q.
    w = Words()
    a = from_rows([0, 1, 2, 0, 1, 2], [b'a'] * 6, w)
    b = from_rows(list(range(6)), [b'a', b'b', b'b', b'b', b'b', b'b'], w)
    raw, mult = audit(a, b, 6, w)
    assert len(raw) == 4 > len(a) + len(b) - 1 == 3
    s['general_explicit_witness'] = {'f': [0, 1, 2, 0, 1, 2],
                                    'Bf': len(a), 'Bg': len(b), 'Bout': len(raw),
                                    'multiplicity': mult}
    for n in range(1, 7):
        for p in itertools.permutations(range(n)):
            for mask in range(1, 1 << n):
                anchors = {x for x in range(n) if mask >> x & 1}
                for labels in ([b'a'] * n, [bytes([x]) for x in range(n)]):
                    absorbing_case(p, anchors, labels, s)
    rng = random.Random(20261202)
    for _ in range(1000):
        n = rng.randrange(1, 65)
        p = list(range(n))
        rng.shuffle(p)
        anchors = {x for x in range(n) if rng.randrange(3) == 0} or {0}
        labels = [bytes(rng.randrange(4) for _ in range(rng.randrange(4))) for x in p]
        absorbing_case(p, anchors, labels, s)
    s['seeded_absorbing_cases'] = 1000
    # Extra n=7 search uses constant labels; exhaustive n<=6 established above.
    # A positive proof below makes the full n=7 search unnecessary, but this
    # deterministic bounded prefix remains a falsifier of that proof.
    for p in itertools.islice(itertools.permutations(range(7)), 256):
        for mask in range(1, 128):
            absorbing_case(p, {x for x in range(7) if mask >> x & 1}, [b'a'] * 7, s)
    s['n7_search_cases'] = 256 * 127
    invalid = [([], 2), ([Band(0, 1, 0, 0)], 2),
               ([Band(0, 2, 1, 0)], 2), ([Band(0, 2, 0, 999)], 2),
               ([Band(1, 2, 0, 0)], 2), ([Band(0, 1, 0, 0), Band(0, 2, 0, 0)], 2)]
    for bands, n in invalid:
        try:
            validate(bands, n, Words())
        except ValueError:
            pass
        else:
            raise AssertionError('invalid map accepted')
    s['invalid_rejections'] = len(invalid)
    for anchors in ([], [(0, 0)], [(0, 3)], [(0, 1), (1, 2)], [(1, 2), (0, 1)]):
        try:
            absorb([Band(0, 2, 0, 0)], anchors, 2, Words())
        except ValueError:
            s['invalid_rejections'] += 1
        else:
            raise AssertionError('invalid anchors accepted')
    s['failures'] = len(s['absorbing_violations'])
    print(json.dumps(s, indent=2, sort_keys=True))
    assert not s['failures']


if __name__ == '__main__':
    main()
