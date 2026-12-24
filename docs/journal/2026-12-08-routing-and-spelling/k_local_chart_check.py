"""Reference checks for local previous factors on the linear suffix array.

The unique sentinel is smaller than every ordinary letter. Matches stop before
the sentinel, and sources can overlap their targets unless requested otherwise.
Run with Python 3. No dependencies or external data.
"""

from collections import Counter
from itertools import product


def suffix_data(text):
    extended = text + "$"
    sa = sorted(range(len(extended)), key=lambda i: extended[i:])
    isa = [0] * len(sa)
    for rank, start in enumerate(sa):
        isa[start] = rank

    def lce(i, j):
        length = 0
        while max(i, j) + length < len(text) and text[i + length] == text[j + length]:
            length += 1
        return length

    bwt = "".join(extended[i - 1] for i in sa)
    lcp = [0] + [lce(i, j) for i, j in zip(sa, sa[1:])]
    return sa, isa, bwt, lcp, lce


def local_lpf(sa, lce, radius, disjoint=False):
    n = len(sa) - 1
    result = [0] * n
    for rank, target in enumerate(sa):
        if target == n:
            continue
        for source in sa[max(0, rank - radius) : rank + radius + 1]:
            if source < target:
                length = lce(target, source)
                if disjoint:
                    length = min(length, target - source)
                result[target] = max(result[target], length)
    return result


def greedy(lpf, threshold):
    copies = []
    target = 0
    while target < len(lpf):
        length = lpf[target]
        if length >= threshold:
            copies.append((target, length))
            target += length
        else:
            target += 1
    return copies


def optimal_coverage(lpf, threshold):
    best = [0] * (len(lpf) + 1)
    for start, limit in enumerate(lpf):
        best[start + 1] = max(best[start + 1], best[start])
        for length in range(threshold, limit + 1):
            best[start + length] = max(best[start + length], best[start] + length)
    return best[-1]


def verify(text, counters):
    sa, isa, bwt, lcp, lce = suffix_data(text)
    n = len(text)
    global_lpf = local_lpf(sa, lce, n)
    for radius in (1, 2, 3):
        lpf = local_lpf(sa, lce, radius)
        for threshold in range(1, min(n, 4) + 1):
            # Edge j lies between ranks j-1 and j. The local rank window
            # [rank-radius, rank+radius] contains all edges tested below.
            long_join = {
                j for j in range(1, len(sa)) if bwt[j - 1] != bwt[j] and lcp[j] >= threshold
            }
            halo = {
                p
                for p, rank in enumerate(isa)
                if any(
                    j in long_join
                    for j in range(max(1, rank - radius + 1), min(n, rank + radius) + 1)
                )
            }
            for p in range(1, n):
                if p not in halo:
                    current = lpf[p] if lpf[p] >= threshold else 0
                    inherited = max(0, lpf[p - 1] - 1)
                    expected = inherited if inherited >= threshold else 0
                    assert current == expected, (text, radius, threshold, p)
                    counters["unmarked profile steps"] += 1

            clusters = {}
            for p in sa:
                if p + threshold <= n:
                    clusters.setdefault(text[p : p + threshold], []).append(p)
            loss = 0
            for starts in clusters.values():
                size = len(starts)
                minima = {
                    p
                    for j, p in enumerate(starts)
                    if p == min(starts[max(0, j - radius) : j + radius + 1])
                }
                assert minima == {p for p in starts if lpf[p] < threshold}
                assert len(minima) - 1 <= (size - 1) // (radius + 1)
                loss += len(minima) - 1
                counters["cluster checks"] += 1
            local_count = sum(v >= threshold for v in lpf)
            global_count = sum(v >= threshold for v in global_lpf)
            assert global_count == sum(v >= threshold for v in lcp)
            assert global_count - local_count == loss

            previous_end = 0
            for p, length in greedy(lpf, threshold):
                if p > previous_end:
                    assert p in halo, (text, radius, threshold, p)
                    counters["gap ends"] += 1
                previous_end = p + length
            counters["threshold profiles"] += 1
    counters["texts"] += 1


def sentinel_padding(counters):
    """Replacing a unique least marker by a long run isolates one long join."""

    def cyclic(text):
        rotations = [text[i:] + text[:i] for i in range(len(text))]
        order = sorted(range(len(text)), key=rotations.__getitem__)
        column = "".join(text[i - 1] for i in order)
        return order, column, rotations

    for size in range(1, 9):
        for word in product("ab", repeat=size):
            payload = "".join(word)
            original = payload + "$"
            n = len(original)
            width = 2 * n + 1
            padded = payload + "$" * width
            sa, column, _ = cyclic(original)
            new_sa, new_column, rotations = cyclic(padded)
            assert new_column == column[:1] + "$" * (width - 1) + column[1:]
            assert new_sa[width:] == sa[1:]
            long_joins = []
            for rank in range(1, len(padded)):
                if new_column[rank - 1] == new_column[rank]:
                    continue
                left, right = (rotations[i] for i in new_sa[rank - 1 : rank + 1])
                lcp = next(j for j in range(len(padded)) if left[j] != right[j])
                if lcp >= n + 1:
                    long_joins.append((rank, lcp))
            assert long_joins == [(1, width - 1)]
            for old_rank in range(1, n):
                anchor = new_sa[width + old_rank - 1]
                sample = (new_sa[1] - anchor) % len(padded)
                assert sample - 1 == n - 1 - sa[old_rank]
                counters["padding anchor queries"] += 1
            counters["padding cases"] += 1


def witnesses():
    text = "abaabab"
    sa, _, _, _, lce = suffix_data(text)
    for disjoint in (False, True):
        lpf = local_lpf(sa, lce, 1, disjoint)
        assert greedy(lpf, 2) == [(3, 3)] and optimal_coverage(lpf, 2) == 4

    text = "ababbabb"
    sa, isa, bwt, _, lce = suffix_data(text)
    assert greedy(local_lpf(sa, lce, 2), 2)[0] == (2, 2)
    rank = isa[2]
    assert bwt[rank - 1] == bwt[rank] == bwt[rank + 1]

    text = "ababbabababb"
    sa, _, _, _, lce = suffix_data(text)
    for disjoint in (False, True):
        scores = [sum(w for _, w in greedy(local_lpf(sa, lce, k, disjoint), 4)) for k in (1, 2)]
        assert scores == [5, 4]


if __name__ == "__main__":
    counters = Counter()
    for alphabet, max_len in (("ab", 10), ("abc", 7)):
        for n in range(1, max_len + 1):
            for word in product(alphabet, repeat=n):
                verify("".join(word), counters)
    witnesses()
    sentinel_padding(counters)
    for key, value in counters.items():
        print(f"{key}: {value:,}")
    print("All checks passed.")
