#!/usr/bin/env python3
"""Independent finite scalar/event oracles for shared-DAG output selection."""
from __future__ import annotations

import hashlib
import importlib.util
import itertools
import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('dag_output_select', HERE / 'select.py')
assert spec and spec.loader
index = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = index
spec.loader.exec_module(index)


def scalar(data):
    out = bytearray()
    i = 0
    while i < len(data):
        byte = data[i]
        if data[i:i + 4] == bytes([byte]) * 4:
            if i + 4 == len(data):
                return bytes(out), 'RunUnfinished'
            out.extend(bytes([byte]) * (4 + data[i + 4]))
            i += 5
        else:
            out.append(byte)
            i += 1
    return bytes(out), None


def events(data):
    """Independent delayed group parser; no transfer/DAG implementation calls."""
    pending = []
    result = []
    for i, byte in enumerate(data):
        if len(pending) == 4:
            result.append((pending[0], 4 + byte, i, False))
            pending = []
        elif pending and pending[0] != byte:
            result.append((pending[0], len(pending), i, False))
            pending = [byte]
        else:
            pending.append(byte)
    if pending and len(pending) != 4:
        result.append((pending[0], len(pending), len(data), True))
    return result


def verify(arena, root, data, all_ranges, counts):
    expected, error = scalar(data)
    assert arena.outcome(root) == (len(expected), error)
    assert arena.emit(root, 0, len(expected)) == expected
    counts['roots'] += 1
    counts['malformed_roots'] += error is not None
    q = 0
    for byte, n, event, terminal in events(data):
        for within in range(n):
            got = arena.select(root, q)
            assert (got.byte, got.event, got.within, got.event_length, got.terminal) == (byte, event, within, n, terminal)
            assert got.byte == expected[q]
            assert got.descents < max(1, arena.node(root).height)
            q += 1
            counts['selects'] += 1
    assert q == len(expected)
    if all_ranges:
        ranges = itertools.combinations_with_replacement(range(len(expected) + 1), 2)
    else:
        ranges = [(0, 0), (len(expected), len(expected)), (0, len(expected)),
                  (len(expected) // 3, 2 * len(expected) // 3)]
    for begin, end in ranges:
        assert arena.emit(root, begin, end) == expected[begin:end]
        counts['ranges'] += 1


def checks():
    counts = dict(roots=0, malformed_roots=0, selects=0, ranges=0, invalid=0)
    for n in range(8):
        for values in itertools.product((0, 1, 255), repeat=n):
            data = bytes(values)
            for shape in ('left', 'right', 'balanced'):
                arena = index.Arena()
                root = arena.from_bytes(data, shape)
                verify(arena, root, data, n <= 4, counts)
    rng = random.Random(20261202)
    for trial in range(500):
        arena = index.Arena()
        if trial % 2:
            word = bytes(rng.randrange(256) for _ in range(rng.randrange(33)))
        else:
            word = b''.join(bytes([rng.randrange(256)]) * rng.randrange(1, 12)
                            for _ in range(rng.randrange(8)))
        root = arena.from_bytes(word)
        repetitions = rng.randrange(9)
        repeated = arena.repeat(root, repetitions)
        verify(arena, repeated, word * repetitions, False, counts)
    arena = index.Arena()
    a = arena.from_bytes(b'aaa')
    b = arena.from_bytes(b'a\x00')
    # Scalar length addition predicts 5; true concatenation emits 4 a bytes.
    assert arena.outcome(a)[0] + arena.outcome(b)[0] == 5
    both = arena.concat(a, b)
    assert arena.emit(both, 0, 4) == b'aaaa'
    assert arena.outcome(both) == (4, None)
    invalid = [lambda: arena.literal(-1), lambda: arena.literal(256), lambda: arena.literal(True),
               lambda: arena.concat(-1, a), lambda: arena.concat(a, arena.node_count),
               lambda: arena.repeat(a, -1), lambda: arena.repeat(a, 1.5),
               lambda: arena.select(a, -1), lambda: arena.select(a, 3),
               lambda: arena.select(0, 0), lambda: arena.select(a, True),
               lambda: arena.emit(a, 2, 1), lambda: arena.emit(a, 0, 4),
               lambda: arena.from_bytes(b'a', 'unknown')]
    for action in invalid:
        try:
            action()
        except ValueError:
            counts['invalid'] += 1
        else:
            raise AssertionError('invalid input accepted')
    # Iterative descent does not require a balanced DAG or Python recursion.
    skew = index.Arena()
    skew_data = bytes([0, 1]) * 750
    skew_root = skew.from_bytes(skew_data, 'left')
    assert skew.emit(skew_root, 1490, 1500) == skew_data[1490:]
    huge = []
    for n in (2**40, 2**50, 2**80):
        arena = index.Arena()
        root = arena.repeat(arena.literal(255), n)
        groups, rem = divmod(n, 5)
        length = groups * 259 + (rem if rem < 4 else 0)
        error = 'RunUnfinished' if rem == 4 else None
        assert arena.outcome(root) == (length, error)
        records = []
        for q in (0, 258, 259, length // 2, length - 1):
            got = arena.select(root, q)
            if q < groups * 259:
                group, within = divmod(q, 259)
                assert (got.event, got.within, got.terminal) == (group * 5 + 4, within, False)
            else:
                assert (got.event, got.within, got.terminal) == (n, q - groups * 259, True)
            assert got.byte == 255
            records.append(dict(offset=q, event=got.event, descents=got.descents))
        huge.append(dict(encoded_length=n, output_length=length, error=error,
                         nodes=arena.node_count, height=arena.node(root).height, selects=records))
    # Nonuniform repeated word: each unit is a^259 b, including final flush.
    arena = index.Arena()
    repetitions = 2**40 + 3
    word = arena.from_bytes(b'aaaa\xffb')
    root = arena.repeat(word, repetitions)
    assert arena.outcome(root) == (260 * repetitions, None)
    for q in (0, 258, 259, 260, 260 * (repetitions // 2) + 259, 260 * repetitions - 1):
        assert arena.select(root, q).byte == (98 if q % 260 == 259 else 97)
    assert arena.emit(root, 257, 263) == b'aabaaa'
    return dict(counts=counts, huge_uniform=huge,
                huge_nonuniform=dict(encoded_length=6 * repetitions, output_length=260 * repetitions,
                                     nodes=arena.node_count, height=arena.node(root).height),
                counterexample=dict(left_hex='616161', right_hex='6100', separate_lengths=5,
                                    concatenated_length=4),
                skew_height=skew.node(skew_root).height, seed=20261202)


if __name__ == '__main__':
    result = checks()
    result['sha256'] = {str(path.relative_to(HERE.parents[2])): hashlib.sha256(path.read_bytes()).hexdigest()
                        for path in (HERE / 'select.py', HERE / 'check.py', index.SOURCE)}
    rendered = json.dumps(result, indent=2, sort_keys=True) + '\n'
    if '--record' in sys.argv:
        target = HERE / 'results.json'
        if target.exists():
            raise FileExistsError('append-only evidence: results.json already exists')
        target.write_text(rendered)
    else:
        assert json.loads((HERE / 'results.json').read_text()) == result
    print(rendered)
