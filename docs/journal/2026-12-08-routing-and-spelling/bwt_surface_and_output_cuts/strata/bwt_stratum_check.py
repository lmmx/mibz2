"""Marked strata of a run-labelled single-cycle LF, including degrees zero.

The input to streaming_profile is the sequence of maximal-run letters in L.
The function keeps O(q) registers. Run this script for exhaustive direct checks.
"""
from collections import Counter
from itertools import groupby, product


def streaming_profile(headers):
    tail_path = {}
    interior_vertices = Counter()
    previous = None
    zero_path = None
    for letter in headers:
        if letter == previous:
            raise ValueError("adjacent run headers must differ")
        path = tail_path.get(letter, letter)
        if previous is None:
            zero_path = path
        else:
            interior_vertices[path] += 1
            tail_path[previous] = path
        previous = letter
    if previous is None:
        raise ValueError("empty column")
    exterior = object()
    tail_path[previous] = exterior
    # Join the end of each bucket to the beginning of the next bucket.
    # The exterior path starts at the right endpoint and has weight zero.
    join = {}
    prior_path = zero_path
    for letter in sorted(tail_path):
        join[prior_path] = letter
        prior_path = tail_path[letter]
    join[prior_path] = exterior
    degrees = []
    while join:
        start = next(iter(join))
        vertex = start
        angle_multiple = 0
        while vertex in join:
            angle_multiple += interior_vertices[vertex]
            vertex = join.pop(vertex)
        assert vertex == start
        degrees.append(angle_multiple - 1)
    return tuple(sorted(degrees))


def endpoint_cycles(headers):
    r = len(headers)
    bottom = [0] + sorted(range(1, r + 1), key=lambda j: headers[j-1]) + [r+1]
    tau = {left: right-1 for left, right in zip(bottom, bottom[1:])}
    labels, degrees = {}, []
    while tau:
        start = vertex = next(iter(tau))
        interior = 0
        while vertex in tau:
            labels[vertex] = len(degrees)
            interior += 0 < vertex < r
            vertex = tau.pop(vertex)
        assert vertex == start
        degrees.append(interior - 1)
    return labels, degrees


def is_one_cycle(column):
    # Stable sort gives inverse LF and hence has the same orbit partition.
    inverse = sorted(range(len(column)), key=column.__getitem__)
    seen = {0}
    i = inverse[0]
    while i not in seen:
        seen.add(i)
        i = inverse[i]
    return len(seen) == len(column)


def verify(column):
    heads = tuple(k for k, _ in groupby(column))
    letters = sorted(set(heads))
    assert heads[0] != letters[0] and heads[-1] != letters[-1]
    ids, orders = endpoint_cycles(heads)
    assert streaming_profile(heads) == tuple(sorted(orders))
    kappa = len(orders)
    assert 1 <= kappa <= len(letters)-1 and min(orders) >= 0
    genus_twice = len(heads) + 1 - kappa
    assert genus_twice % 2 == 0 and sum(orders) == genus_twice-2
    # The boundary map on letter-constant weights is an oriented incidence
    # matrix of a single walk through all marked classes in alphabet order.
    visited = {ids[0]}
    previous_end = ids[0]
    for letter in letters:
        places = [i for i, c in enumerate(heads, 1) if c == letter]
        start, end = places[0]-1, places[-1]
        assert ids[start] == previous_end
        incidence = Counter()
        for i in places:
            incidence[ids[i]] += 1
            incidence[ids[i-1]] -= 1
        direct = Counter({ids[end]: 1})
        direct[ids[start]] -= 1
        assert incidence == direct
        visited.add(ids[end])
        previous_end = ids[end]
    assert visited == set(ids.values())
    return kappa


def main():
    for alphabet_size, limit in ((2, 14), (3, 9), (4, 7)):
        checked = 0
        for n in range(2, limit+1):
            for col in product(range(alphabet_size), repeat=n):
                if len(set(col)) == alphabet_size and is_one_cycle(col):
                    verify(col)
                    checked += 1
        print(f"alphabet {alphabet_size}, length through {limit}: {checked} single-cycle columns")
    for q in range(2, 257):
        sharp = tuple(range(1, q)) + (0,)
        assert is_one_cycle(sharp) and verify(sharp) == q-1
        positive = sharp[:1] + tuple(z for a, b in zip(sharp, sharp[1:])
                                      for z in (b, a, b))
        assert is_one_cycle(positive) and verify(positive) == q-1
        assert streaming_profile(positive) == (2,) * (q-1)
    print("All direct endpoint, seam-incidence and marked-stratum checks passed.")


if __name__ == "__main__":
    main()
