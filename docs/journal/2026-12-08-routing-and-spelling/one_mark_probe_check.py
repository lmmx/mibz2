"""Replay the disjoint-record lower bounds and the Fibonacci splice formula.

Run with Python 3 and assertions enabled. A run record is (letter, width).
The dense construction uses cyclic BWTs with a designated primary row.
The two-letter construction also runs with a unique smallest sentinel.
"""

from itertools import groupby


def records(column):
    return [(letter, sum(1 for _ in group)) for letter, group in groupby(column)]


def lf_ranks(column, anchor):
    order = sorted(range(len(column)), key=column.__getitem__)
    successor = [0] * len(column)
    for destination, source in enumerate(order):
        successor[source] = destination
    rank = {}
    row = anchor
    while row not in rank:
        rank[row] = len(rank)
        row = successor[row]
    assert row == anchor and len(rank) == len(column)
    return rank


def record_support(base, variant):
    assert len(base) == len(variant)
    return {i for i, (x, y) in enumerate(zip(base, variant)) if x != y}


def euler(edges, start, vertices, alphabet):
    """In the prepending graph, edge e goes from e % vertices to e // alphabet."""
    outgoing = [[] for _ in range(vertices)]
    for edge in edges:
        outgoing[edge % vertices].append(edge)
    stack = [(start, None)]
    tour = []
    while stack:
        vertex = stack[-1][0]
        if outgoing[vertex]:
            edge = outgoing[vertex].pop()
            stack.append((edge // alphabet, edge))
        else:
            _, edge = stack.pop()
            if edge is not None:
                tour.append(edge)
    return tour[::-1]


def dense(k):
    alphabet = 5
    m = alphabet**k
    n = alphabet * m
    vertices = euler(range(m), 0, m // alphabet, alphabet)
    assert len(set(vertices)) == m
    hamilton = [alphabet * vertices[(i + 1) % m] + v % alphabet
                for i, v in enumerate(vertices)]
    residual = euler(sorted(set(range(n)) - set(hamilton)),
                     hamilton[0] % m, m, alphabet)
    tour = hamilton + residual
    assert len(set(tour)) == n
    column = [0] * n
    for edge, successor in zip(tour, tour[1:] + tour[:1]):
        assert edge // alphabet == successor % m
        column[edge] = successor // m

    anchor, query = hamilton[0], residual[0]
    base = records(column)
    assert lf_ranks(column, anchor)[query] == m
    residual_rank = {edge: i for i, edge in enumerate(residual)}
    used = set()
    cases = 0
    for a in hamilton:
        if a % alphabet not in (1, 2, 3):
            continue
        start = a - a % alphabet
        b, c = sorted(({start + 1, start + 2, start + 3} - {a}),
                      key=residual_rank.__getitem__)
        variant = column[:]
        variant[a], variant[b], variant[c] = column[b], column[c], column[a]
        changed = record_support(base, records(variant))
        assert len(changed) == 3 and used.isdisjoint(changed)
        used.update(changed)
        expected = m + residual_rank[c] - residual_rank[b]
        assert lf_ranks(variant, anchor)[query] == expected

        # A largest-symbol run before the last row stretches one orbit edge.
        padding = 14 * (len(base) + 1) - n
        def padded(word):
            return word[:-1] + [alphabet] * padding + word[-1:]
        def new_row(x):
            return x if x < n - 1 else x + padding
        padded_records = records(padded(variant))
        assert record_support(records(padded(column)), padded_records) == changed
        assert len(padded(variant)) == 14 * len(padded_records)
        for word, rank in ((column, m), (variant, expected)):
            assert lf_ranks(padded(word), new_row(anchor))[new_row(query)] % padding == rank
        cases += 1
    assert cases == 3 * m // 5
    print(f'dense k={k}: {n} rows, {len(base)} runs, {cases} disjoint triples')


def binary_case(k, change, sentinel):
    """A length transfer across the queried text position moves two BWT ones.

    Length ranks j decrease strictly. All perturbed pairs straddle the shortest
    run in physical text order, so the last sorted rotation moves one byte.
    """
    lengths = {j: 4 * (k - j + 1) for j in range(1, k + 1)}
    if change:
        lengths[change] += 1
        lengths[change + 1] -= 1
    before = list(range(2, k - 1, 4))
    indices = [1] + before + [k] + [i for i in range(2, k) if i not in before]
    text = ''.join('0' * lengths[i] + '1' for i in indices)
    if sentinel:
        text += '$'
        order = sorted(range(len(text)), key=lambda i: text[i:])
    else:
        order = sorted(range(len(text)), key=lambda i: text[i:] + text[:i])
    return records([text[i - 1] for i in order]), order.index(0), order[-1]


def binary_checks(k, sentinel):
    base, primary, answer = binary_case(k, None, sentinel)
    used = set()
    for h in range(2, k - 1, 4):
        recs, primary2, answer2 = binary_case(k, h, sentinel)
        diff = record_support(base, recs)
        assert answer2 == answer + 1 and primary == primary2
        assert len(diff) == 3 and used.isdisjoint(diff)
        used.update(diff)
    print(f'binary k={k} sentinel={sentinel}: {len(used) // 3} disjoint triples')


def fibonacci_splice(k, a, b):
    width = a + b
    inverse = a if a * a % width == 1 else -a
    assert a * inverse % width == 1
    j = x = 0
    for t in range(k * width):
        assert j * width + (x * inverse % width) == t
        x = (x + a) % width
        if x == 0:
            j = (j + 1) % k
    assert (j, x) == (0, 0)


if __name__ == '__main__':
    for order in (1, 2, 3):
        dense(order)
    for pair_count in (1, 2, 3, 4):
        for with_sentinel in (False, True):
            binary_checks(4 * pair_count + 2, with_sentinel)
    for modules in (1, 4, 7):
        for widths in ((8, 13), (55, 89), (377, 610)):
            fibonacci_splice(modules, *widths)
    print('All checks passed, including 9 Fibonacci splices.')
