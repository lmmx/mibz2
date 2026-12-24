"""Check affine corrections on RLE1 adjacency chains and a square-free counterexample.

Run with Python 3.10 or later. The suffix array uses the empty suffix as a
unique least endmarker. All offsets and RLE1 weights count decoded bytes.
"""

from itertools import groupby, product
from random import Random


def suffix_order(text):
    sa = sorted(range(len(text) + 1), key=lambda p: text[p:])
    rank = [0] * len(sa)
    for i, p in enumerate(sa):
        rank[p] = i
    bwt = [-1 if p == 0 else text[p - 1] for p in sa]
    return sa, rank, sum(1 for _ in groupby(bwt))


def forward_chains(text, sa, rank, runs):
    """Orient equal-BWT adjacency edges in increasing text-position order."""
    size = len(text)
    successor = {}
    predecessors = set()
    for i in range(size):
        p, q = sa[i : i + 2]
        if max(p, q) < size and text[p] == text[q] and rank[q + 1] == rank[p + 1] + 1:
            successor[i] = rank[p + 1]
            predecessors.add(rank[p + 1])
    assert len(predecessors) == len(successor) == len(sa) - runs

    traversed = 0
    for i in range(size):
        if i in predecessors:
            continue
        chain = []
        while i in successor:
            chain.append((sa[i], sa[i + 1]))
            i = successor[i]
        traversed += len(chain)
        yield chain
    assert traversed == len(successor)


def direct_decode(text):
    states = []
    offsets = [0]
    previous, streak = -1, 0
    for x in text:
        states.append((previous, streak))
        if streak == 4:
            weight = x
            previous, streak = -1, 0
        else:
            weight = 1
            streak = streak + 1 if x == previous else 1
            previous = x
        offsets.append(offsets[-1] + weight)
    return states, offsets


def unary_weight(state, x, length):
    previous, streak = state
    phase = streak if streak == 4 or previous == x else 0
    return length + (x - 1) * ((phase + length) // 5)


def physical_regions(text, states, offsets):
    size = len(text)
    cuts = {0, size}
    unary = [False] * size
    follower = [False] * size
    begin = 0
    for _, occurrences in groupby(text):
        end = begin + sum(1 for _ in occurrences)
        if end - begin >= 4:
            cuts.update((begin, end))
            unary[begin:end] = [True] * (end - begin)
            if end < size:
                cuts.add(end + 1)
                follower[end] = True
        begin = end
    boundaries = sorted(cuts)
    region = [0] * size
    reconstructed = 0
    for idx, (lo, hi) in enumerate(zip(boundaries, boundaries[1:])):
        region[lo:hi] = [idx] * (hi - lo)
        for length in range(1, hi - lo + 1):
            if unary[lo]:
                weight = unary_weight(states[lo], text[lo], length)
            elif follower[lo]:
                assert hi == lo + 1
                weight = text[lo] if states[lo][1] == 4 else 1
            else:
                weight = length
            assert reconstructed + weight == offsets[lo + length]
        reconstructed += weight
    return region, unary, follower, len(cuts - {0, size})


def check_rle(text):
    sa, rank, runs = suffix_order(text)
    states, offsets = direct_decode(text)
    region, unary, follower, cuts = physical_regions(text, states, offsets)
    samples = 0
    for chain in forward_chains(text, sa, rank, runs):
        for _, edges in groupby(chain, lambda pair: (region[pair[0]], region[pair[1]])):
            samples += 1
            segment = list(edges)
            p, q = segment[0]
            base = offsets[q] - offsets[p]
            x = text[p]
            for j, edge in enumerate(segment, 1):
                assert edge == (p + j - 1, q + j - 1)
                if unary[p] or unary[q]:
                    assert text[p + j - 1] == x
                    correction = unary_weight(states[q], x, j) - unary_weight(states[p], x, j)
                elif follower[p] or follower[q]:
                    assert len(segment) == 1
                    correction = (x - 1) * (int(states[q][1] == 4) - int(states[p][1] == 4))
                else:
                    correction = 0
                assert base + correction == offsets[q + j] - offsets[p + j]
    assert samples <= runs - 1 + 2 * cuts
    return samples


def square_free(word):
    for distance in range(1, len(word) // 2 + 1):
        matches = 0
        for i in range(len(word) - distance):
            matches = matches + 1 if word[i] == word[i + distance] else 0
            if matches >= distance:
                return False
    return True


def check_thue(m):
    images = (bytes((0, 1, 2)), bytes((0, 2)), bytes((1,)))
    word = bytes((0,))
    while len(word) < m:
        word = b"".join(images[c] for c in word)
    word = bytes(c + 2 for c in word[:m])
    assert square_free(word)
    text = word + bytes((1,)) + word
    sa, rank, runs = suffix_order(text)

    # The separator enters state 1. In state 1 each ordinary letter x
    # contributes x extra units relative to state 0.
    offsets = [0]
    seen = False
    for x in text:
        offsets.append(offsets[-1] + 1 + (x if seen else 0))
        seen |= x == 1
    shift = m + 1
    differences = [offsets[j + shift] - offsets[j] for j in range(m + 1)]
    assert bytes(b - a for a, b in zip(differences, differences[1:])) == word
    assert all(abs(rank[j] - rank[j + shift]) == 1 for j in range(m + 1))
    matching = [(j + shift, j) for j in range(m)]
    assert any(chain == matching for chain in forward_chains(text, sa, rank, runs))
    return runs


def check_period_orbits():
    """Compare a lap-orbit prediction with a byte-by-byte two-state walk."""
    rng = Random(150626)
    transient = long_orbit = nonzero = offsets_checked = 0
    for _ in range(1000):
        states = rng.randrange(2, 8)
        letters = rng.randrange(2, 5)
        transition = [[rng.randrange(states) for _ in range(letters)] for _ in range(states)]
        weight = [[rng.randrange(8) for _ in range(letters)] for _ in range(states)]
        word = [rng.randrange(letters) for _ in range(rng.randrange(1, 9))]
        start = tuple(rng.sample(range(states), 2))

        # Compute the one-lap action and the within-lap profile for each state.
        profiles = []
        for state in range(states):
            partial = [0]
            for a in word:
                partial.append(partial[-1] + weight[state][a])
                state = transition[state][a]
            profiles.append((state, partial))
        pair = start
        seen, orbit, base = {}, [], [0]
        while pair not in seen:
            seen[pair] = len(orbit)
            orbit.append(pair)
            (u, left), (v, right) = (profiles[q] for q in pair)
            base.append(base[-1] + right[-1] - left[-1])
            pair = (u, v)
        first = seen[pair]
        period = len(orbit) - first
        drift = base[-1] - base[first]
        transient += first > 0
        long_orbit += period > 1
        nonzero += drift != 0

        u, v = start
        actual = 0
        for lap in range(first + 4 * period + 1):
            cycles = max(0, (lap - first) // period)
            i = lap - cycles * period
            left, right = (profiles[q][1] for q in orbit[i])
            for j, a in enumerate(word, 1):
                actual += weight[v][a] - weight[u][a]
                u, v = transition[u][a], transition[v][a]
                assert actual == base[i] + cycles * drift + right[j] - left[j]
                offsets_checked += 1
    assert min(transient, long_orbit, nonzero) > 0
    print(
        f"Pair orbits: 1000 machines, {offsets_checked} offsets, "
        f"{transient} transients, {long_orbit} multi-lap cycles, {nonzero} nonzero drifts"
    )


def main():
    exhaustive = samples = 0
    for alphabet, maximum in [((0, 5), 11), ((1, 2, 255), 7)]:
        for length in range(maximum + 1):
            for word in product(alphabet, repeat=length):
                samples += check_rle(bytes(word))
                exhaustive += 1
    rng = Random(20261208)
    for _ in range(500):
        word = bytes(rng.choices((0, 1, 2, 3, 255), k=rng.randrange(1, 120)))
        samples += check_rle(word)
        word = b"".join(
            bytes((rng.choice((0, 1, 2, 9, 255)),)) * rng.randrange(1, 21)
            for _ in range(rng.randrange(1, 15))
        )
        samples += check_rle(word)
    print(f"RLE1: {exhaustive} exhaustive + 1000 seeded texts, {samples} segments checked")
    check_period_orbits()
    for m in (96, 192, 384, 768, 1536):
        print(f"Thue: m={m}, r={check_thue(m)}, square-free chain edges={m}")


if __name__ == "__main__":
    main()
