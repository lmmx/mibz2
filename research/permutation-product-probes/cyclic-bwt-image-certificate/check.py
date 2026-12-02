#!/usr/bin/env python3
"""Exact cyclic-BWT image reference, plus independent exhaustive falsifier."""

import itertools
import json
import resource
import time


def least_rotation(word):
    """Booth's two-candidate elimination; return the least rotation as bytes."""
    n = len(word)
    if not n:
        raise ValueError('empty word')
    doubled = word + word
    i, j, matched = 0, 1, 0
    while i < n and j < n and matched < n:
        a, b = doubled[i + matched], doubled[j + matched]
        if a == b:
            matched += 1
            continue
        if a > b:
            i += matched + 1
            if i <= j:
                i = j + 1
        else:
            j += matched + 1
            if j <= i:
                j = i + 1
        matched = 0
    start = min(i, j)
    return doubled[start:start + n]


def primitive(word):
    """Linear prefix-function period test, independent of cycle structure."""
    pi = [0] * len(word)
    for i in range(1, len(word)):
        j = pi[i - 1]
        while j and word[i] != word[j]:
            j = pi[j - 1]
        if word[i] == word[j]:
            j += 1
        pi[i] = j
    period = len(word) - pi[-1]
    return period == len(word) or len(word) % period != 0


def stable_maps(column):
    if not isinstance(column, bytes) or not column:
        raise ValueError('expected a nonempty bytes column')
    counts = [0] * 256
    for symbol in column:
        counts[symbol] += 1
    offsets, total = [], 0
    for count in counts:
        offsets.append(total)
        total += count
    seen = [0] * 256
    lf = []
    fl = [0] * len(column)
    for row, symbol in enumerate(column):
        target = offsets[symbol] + seen[symbol]
        seen[symbol] += 1
        lf.append(target)
        fl[target] = row
    first = b''.join(bytes([symbol]) * count for symbol, count in enumerate(counts))
    return first, lf, fl


def certify(column):
    """Return (primitive necklace, multiplicity), or None for a nonimage."""
    first, _, fl = stable_maps(column)
    visited = bytearray(len(column))
    common = None
    cycles = 0
    for start in range(len(column)):
        if visited[start]:
            continue
        row = start
        word = bytearray()
        while not visited[row]:
            visited[row] = 1
            word.append(first[row])
            row = fl[row]
        assert row == start  # stable_maps constructs a bijection
        word = bytes(word)
        if not primitive(word):
            raise AssertionError('stable-LF cycle word was nonprimitive')
        canonical = least_rotation(word)
        if common is None:
            common = canonical
        elif canonical != common:
            return None
        cycles += 1
    return common, cycles


def rotations(word):
    return sorted(word[i:] + word[:i] for i in range(len(word)))


def bwt(word):
    return bytes(row[-1] for row in rotations(word))


def marked_forward(column, row):
    first, _, fl = stable_maps(column)
    out = bytearray()
    for _ in column:
        out.append(first[row])
        row = fl[row]
    return bytes(out)


def run():
    began = time.process_time()
    counts = {'columns': 0, 'accepted': 0, 'rejected': 0, 'marked_rows': 0,
              'least_rotation_checks': 0, 'primitive_checks': 0}
    by_length = []
    for alphabet, maximum in ((2, 12), (3, 8)):
        for n in range(1, maximum + 1):
            words = [bytes(w) for w in itertools.product(range(alphabet), repeat=n)]
            images = {bwt(word) for word in words}
            accepted = 0
            for column in words:
                naive = min(rotations(column))
                assert least_rotation(column) == naive
                counts['least_rotation_checks'] += 1
                expected_primitive = all(column != column[:d] * (n // d)
                                         for d in range(1, n) if n % d == 0)
                assert primitive(column) == expected_primitive
                counts['primitive_checks'] += 1
                result = certify(column)
                assert (result is not None) == (column in images), (column, result)
                counts['columns'] += 1
                if result is None:
                    counts['rejected'] += 1
                    continue
                accepted += 1
                counts['accepted'] += 1
                word, multiplicity = result
                source = word * multiplicity
                assert len(source) == n and bwt(source) == column
                for row, expected in enumerate(rotations(source)):
                    assert marked_forward(column, row) == expected
                    counts['marked_rows'] += 1
            by_length.append({'alphabet': alphabet, 'n': n, 'images': len(images),
                              'accepted': accepted, 'columns': len(words)})
    invalid = [b'', '', 'ab', [0, 1], (0, 1), None, 3, bytearray(b'ab')]
    for column in invalid:
        try:
            certify(column)
        except ValueError:
            pass
        else:
            raise AssertionError(('accepted malformed input', repr(column)))
    # Two cycles are necessary for the periodic source abab, yet image-valid.
    assert certify(b'bbaa') == (b'ab', 2)
    # Equal length cycles (both singleton), and a terminating marked walk,
    # do not establish image validity.
    assert certify(b'ab') is None
    assert marked_forward(b'ab', 0) == b'aa'
    # Same multiplicity and same symbol inventory need not mean same necklace.
    assert least_rotation(b'aabb') != least_rotation(b'abab')
    result = {'counts': counts, 'by_length': by_length, 'invalid_rejections': len(invalid),
              'counterexamples': {'valid_multicycle': 'bbaa',
                                 'equal_cycle_lengths_invalid': 'ab',
                                 'invalid_marked_output': 'aa'},
              'failures': 0}
    print(json.dumps(result, indent=2, sort_keys=True))
    usage = resource.getrusage(resource.RUSAGE_SELF)
    print(json.dumps({'cpu_seconds': time.process_time() - began,
                      'max_rss_kib': usage.ru_maxrss}), file=__import__('sys').stderr)


if __name__ == '__main__':
    run()
