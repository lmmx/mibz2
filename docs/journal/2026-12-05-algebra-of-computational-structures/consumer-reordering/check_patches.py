#!/usr/bin/env python3
"""Independent finite checks of the compulsory-end patch/capacity tradeoff.

A bit names the byte BEFORE its gap. In particular, a high compulsory end
forbids committing that byte, even when an interval crosses the marked seam.
No corpus input or parser from the census is used.
"""

from collections import Counter
from functools import lru_cache
from itertools import product


@lru_cache(maxsize=None)
def patches(n, mask):
    """Connected components of committed bytes on a circle."""
    if mask == (1 << n) - 1:
        return 1
    return sum(1 for pos in range(n) if mask & (1 << pos) and not mask & (1 << ((pos - 1) % n)))


def subsets(mask):
    current = mask
    while current:
        yield current
        current = (current - 1) & mask
    yield 0


@lru_cache(maxsize=None)
def capacity_curve(n, low, high):
    """Pending lower bound indexed by maximum connected committed regions."""
    assert low & high == 0
    if high:
        first_high = (high & -high).bit_length() - 1
        gaps = []
        weight = 0
        for step in range(1, n + 1):
            bit = 1 << ((first_high + step) % n)
            if bit & high:
                gaps.append(weight)
                weight = 0
            elif bit & low:
                weight += 1
        gaps.sort(reverse=True)
    else:
        gaps = [low.bit_count()]
    result = [low.bit_count()]
    for budget in range(n):
        result.append(result[-1] - (gaps[budget] if budget < len(gaps) else 0))
    return tuple(result)


def check_relaxation(max_n, tally):
    """Optimize independently by enumerating every publishable byte mask."""
    for n in range(1, max_n + 1):
        full = (1 << n) - 1
        for high in subsets(full):
            available = full ^ high
            for low in subsets(available):
                expected = capacity_curve(n, low, high)
                actual = [low.bit_count()] * (n + 1)
                least_patches = [n + 1] * (low.bit_count() + 1)
                for placed in subsets(available):
                    count = patches(n, placed)
                    pending = (low & ~placed).bit_count()
                    actual[count] = min(actual[count], pending)
                    least_patches[pending] = min(least_patches[pending], count)
                    tally["relaxed_masks"] += 1
                for budget in range(1, n + 1):
                    actual[budget] = min(actual[budget], actual[budget - 1])
                assert tuple(actual) == expected, (n, low, high, actual, expected)
                for cap in range(len(least_patches)):
                    if cap:
                        least_patches[cap] = min(least_patches[cap], least_patches[cap - 1])
                    implied = next(k for k, backlog in enumerate(expected) if backlog <= cap)
                    assert implied == least_patches[cap], (n, low, high, cap)
                tally["relaxed_circles"] += 1


def circular_tokens(data, ends):
    """Return the byte string and position mask of every chosen cyclic word."""
    n = len(data)
    chosen = [pos for pos in range(n) if ends & (1 << pos)]
    result = []
    for i, end in enumerate(chosen):
        start = (chosen[i - 1] + 1) % n
        length = (end - start) % n + 1
        positions = [(start + j) % n for j in range(length)]
        word = bytes(data[pos] for pos in positions)
        result.append((word, sum(1 << pos for pos in positions)))
    return result


def check_word_schedules(sigma, max_n, tally):
    """Build all native cyclic dictionaries, refactor, and publish full tokens.

    Add every single letter, allow synonyms to exchange occurrences, and lift
    the multiplicity limit on every spelling. For each permitted output parse
    supply its own inventory in byte-bucket order. This relaxation contains
    every parse that obeys a fixed inventory. An arbitrary subset of arrived
    occurrences can already be placed in any of the final byte addresses.
    """
    for n in range(1, max_n + 1):
        full = (1 << n) - 1
        for data in map(bytes, product(range(sigma), repeat=n)):
            parses = []
            dictionaries = set()
            literals = {bytes([b]) for b in data}
            for ends in range(1, full + 1):
                tokens = circular_tokens(data, ends)
                words = frozenset(word for word, positions in tokens)
                parses.append((ends, tokens, words))
                dictionaries.add(frozenset(literals | words))
            for vocabulary in dictionaries:
                legal = [(e, t) for e, t, w in parses if w <= vocabulary]
                forced = full
                for ends, _ in legal:
                    forced &= ends
                tally["text_vocabulary_pairs"] += 1
                for threshold in range(-1, sigma):
                    early = sum(1 << i for i, b in enumerate(data) if b <= threshold)
                    curve = capacity_curve(n, forced & early, forced & ~early)
                    for ends, tokens in legal:
                        arrived = [mask for w, mask in tokens if w[-1] <= threshold]
                        for chosen in range(1 << len(arrived)):
                            placed = 0
                            for j, word_mask in enumerate(arrived):
                                if chosen & (1 << j):
                                    placed |= word_mask
                            count = patches(n, placed)
                            pending = len(arrived) - chosen.bit_count()
                            assert pending >= curve[count], (
                                data,
                                vocabulary,
                                ends,
                                threshold,
                                chosen,
                                placed,
                                pending,
                                curve,
                            )
                            tally["whole_word_partial_schedules"] += 1


if __name__ == "__main__":
    counts = Counter()
    check_relaxation(8, counts)
    check_word_schedules(2, 6, counts)
    check_word_schedules(3, 4, counts)
    for key, value in sorted(counts.items()):
        print(f"{key}\t{value}")
