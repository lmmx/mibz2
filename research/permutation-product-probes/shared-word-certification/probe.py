#!/usr/bin/env python3
"""Collision-free batch shortcut certification; standalone proof/work-count probe."""

import hashlib
import itertools
import json
import random
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Query:
    start: int
    target: int
    steps: int
    word_id: int


def valid_query(query, n, words):
    fields = (query.start, query.target, query.steps, query.word_id)
    return (all(type(x) is int for x in fields)
            and 0 <= query.start < n and 0 <= query.target < n
            and 0 <= query.word_id < len(words)
            and query.steps >= 2
            and query.steps == len(words[query.word_id]))


def verify(p, labels, words, queries):
    """Return exact per-query validity and deterministic accounting.

    Invalid base/dictionary inputs raise ValueError. Malformed query fields are
    rejected individually. Dictionary words and labels must be bytes. No hash
    digest ever stands in for exact equality; dict compares complete pair keys.
    """
    n = len(p)
    if not isinstance(labels, bytes) or len(labels) != n:
        raise ValueError('label dimensions/type')
    seen = [False] * n
    for target in p:
        if type(target) is not int or not 0 <= target < n or seen[target]:
            raise ValueError('not a finite bijection')
        seen[target] = True
    if any(not isinstance(word, bytes) for word in words):
        raise ValueError('dictionary word type')

    max_length = max(map(len, words), default=0)
    levels = max(1, max_length.bit_length())
    accepted = [valid_query(q, n, words) for q in queries]
    positions = [q.start if ok else 0 for q, ok in zip(queries, accepted)]
    scheduled = [i for i, ok in enumerate(accepted) if ok]
    stats = dict(rows=n, dictionary_bytes=sum(map(len, words)),
                 dictionary_entries=len(words), queries=len(queries),
                 levels=levels, base_pairs=0, base_jump_compositions=0,
                 dictionary_pairs=0, dictionary_partition_bit_tests=0,
                 setup_scalar_items=4 * n + sum(map(len, words)) + 4 * len(words) + 3 * len(queries),
                 query_bit_tests=0,
                 query_comparisons=0, target_comparisons=0, max_intern_entries=0,
                 max_live_chunk_ranks=0)

    # Every byte is read once here; chunk reduction does <D further pair calls.
    chunks = []
    for word_id, word in enumerate(words):
        offset = 0
        for level in range(len(word).bit_length()):
            stats['dictionary_partition_bit_tests'] += 1
            length = 1 << level
            if len(word) & length:
                chunks.append((word_id, level, list(word[offset:offset + length])))
                offset += length
        assert offset == len(word)
    ranks, jumps = list(labels), list(p)

    for level in range(levels):
        stats['max_live_chunk_ranks'] = max(
            stats['max_live_chunk_ranks'], sum(len(c[2]) for c in chunks))
        ready = {word_id: ids[0] for word_id, height, ids in chunks if height == level}
        bit = 1 << level
        for i in scheduled:
            query = queries[i]
            stats['query_bit_tests'] += 1
            if query.steps & bit:
                row = positions[i]
                accepted[i] &= ranks[row] == ready[query.word_id]
                positions[i] = jumps[row]
                stats['query_comparisons'] += 1
        if level + 1 == levels:
            break

        # IDs are meaningful only at this level, in this shared exact interner.
        intern = {}

        def pair(left, right):
            key = (left, right)
            if key not in intern:
                intern[key] = len(intern)
            return intern[key]

        next_ranks = [pair(ranks[row], ranks[jumps[row]]) for row in range(n)]
        next_jumps = [jumps[jumps[row]] for row in range(n)]
        stats['base_pairs'] += n
        stats['base_jump_compositions'] += n
        next_chunks = []
        for word_id, height, ids in chunks:
            if height > level:
                reduced = [pair(ids[j], ids[j + 1]) for j in range(0, len(ids), 2)]
                stats['dictionary_pairs'] += len(reduced)
                next_chunks.append((word_id, height, reduced))
        stats['max_intern_entries'] = max(stats['max_intern_entries'], len(intern))
        ranks, jumps, chunks = next_ranks, next_jumps, next_chunks
        # Do not retain an interner or prior power table between levels.
        del intern, next_ranks, next_jumps, next_chunks

    for i in scheduled:
        accepted[i] &= positions[i] == queries[i].target
        stats['target_comparisons'] += 1
    stats['counted_pair_and_query_operations'] = sum(stats[key] for key in (
        'base_pairs', 'dictionary_pairs', 'query_comparisons', 'target_comparisons'))
    stats['charged_work_units'] = stats['counted_pair_and_query_operations'] + sum(
        stats[key] for key in ('base_jump_compositions', 'query_bit_tests',
                              'setup_scalar_items', 'dictionary_partition_bit_tests'))
    return accepted, stats


def walk(p, labels, start, steps):
    out, row = bytearray(), start
    for _ in range(steps):
        out.append(labels[row])
        row = p[row]
    return bytes(out), row


def direct(p, labels, words, query):
    if not valid_query(query, len(p), words):
        return False
    word, target = walk(p, labels, query.start, query.steps)
    return word == words[query.word_id] and target == query.target


def exercise(p, labels, lengths):
    words, queries = [], []
    for start in range(len(p)):
        for steps in lengths:
            word, target = walk(p, labels, start, steps)
            word_id = len(words)
            words.append(word)
            queries.append(Query(start, target, steps, word_id))
            queries.append(Query(start, target, steps + 1, word_id))
            if len(p) > 1:
                queries.append(Query(start, (target + 1) % len(p), steps, word_id))
            corrupted = bytearray(word)
            corrupted[steps // 2] ^= 1
            words.append(bytes(corrupted))
            queries.append(Query(start, target, steps, word_id + 1))
    actual, stats = verify(p, labels, words, queries)
    expected = [direct(p, labels, words, query) for query in queries]
    assert actual == expected, (p, labels, queries[actual.index(False)])
    assert stats['dictionary_pairs'] <= stats['dictionary_bytes']
    assert stats['max_live_chunk_ranks'] <= stats['dictionary_bytes']
    assert stats['base_pairs'] == len(p) * (stats['levels'] - 1)
    return len(queries)


def main():
    report = {'seed': 20261202, 'permutations': 0, 'exhaustive_queries': 0}
    for n in range(1, 7):
        label_families = {bytes(n), bytes(i % 2 for i in range(n)), bytes(range(n))}
        for permutation in itertools.permutations(range(n)):
            report['permutations'] += 1
            for labels in sorted(label_families):
                report['exhaustive_queries'] += exercise(
                    permutation, labels, range(2, 2 * n + 2))
    rng = random.Random(report['seed'])
    report['random_cases'] = 300
    report['random_queries'] = 0
    for _ in range(report['random_cases']):
        n = rng.randrange(1, 65)
        p = list(range(n))
        rng.shuffle(p)
        labels = bytes(rng.randrange(4) for _ in p)
        lengths = sorted({2, 3, 16, 255, 256, rng.randrange(2, 257)})
        report['random_queries'] += exercise(p, labels, lengths)
    assert verify([], b'', [], [])[0] == []
    assert verify([], b'', [b''] * 1000, [])[0] == []
    report['zero_byte_dictionary_entries'] = 1000
    assert verify([0], b'a', [b'aa'], [Query(0, 0, 2, 0)])[0] == [True]
    malformed = [Query(-1, 0, 2, 0), Query(1, 0, 2, 0), Query(0, 1, 2, 0),
                 Query(0, 0, 1, 0), Query(0, 0, 3, 0), Query(0, 0, 2, -1),
                 Query(0, 0, 2, 1), Query(0, 0, 2.0, 0)]
    assert verify([0], b'a', [b'aa'], malformed)[0] == [False] * len(malformed)
    bad_bases = [([0, 0], b'aa', []), ([1], b'a', []), ([-1], b'a', []),
                 ([0], b'', []), ([0], b'a', ['aa'])]
    for args in bad_bases:
        try:
            verify(*args, [])
        except ValueError:
            pass
        else:
            raise AssertionError('accepted invalid base/dictionary')
    report['malformed_rejections'] = len(malformed) + len(bad_bases)

    n = 4096
    p = [(i + 1) % n for i in range(n)]
    report['work_cells'] = []
    for name, length, count, distinct in [
            ('shared-short', 16, n, False), ('shared-unaligned', 255, n, False),
            ('shared-long', 4096, n, False), ('sparse-short', 16, 4, False),
            ('single-long', 4096, 1, False), ('distinct-short', 16, n, True)]:
        labels = bytes(rng.randrange(256) for _ in p) if distinct else bytes(n)
        words = [walk(p, labels, i, length)[0] for i in range(count)] if distinct else [bytes(length)]
        queries = [Query(i, (i + length) % n, length, i if distinct else 0) for i in range(count)]
        actual, stats = verify(p, labels, words, queries)
        assert all(actual)
        stats.update(name=name, direct_labelled_steps=length * count,
                     all_exact=True, length=length)
        stats['step_to_operation_ratio'] = stats['direct_labelled_steps'] / stats['counted_pair_and_query_operations']
        stats['step_to_charged_work_ratio'] = stats['direct_labelled_steps'] / stats['charged_work_units']
        report['work_cells'].append(stats)
    assert report['work_cells'][2]['step_to_operation_ratio'] >= 4
    assert report['work_cells'][3]['step_to_operation_ratio'] < 1
    report['long_periodic_queries'] = exercise([1, 0, 2], b'aba', [4095, 4096, 4097])
    report['failures'] = 0
    report['implementation_sha256'] = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == '__main__':
    main()
