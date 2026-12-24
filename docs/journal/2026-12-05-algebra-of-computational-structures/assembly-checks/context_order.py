"""Exhaustive checks for the context-order results in assembly.md (Python stdlib)."""

from collections import Counter, defaultdict
from fractions import Fraction
from itertools import groupby, permutations, product
from math import factorial, prod


def factor_counts(word, k):
    text = word * (2 + k // len(word))
    return Counter(text[i : i + k] for i in range(len(word)))


def exits(word, k):
    data = defaultdict(Counter)
    for edge, count in factor_counts(word, k + 1).items():
        data[edge[:-1]][edge[-1]] = count
    return data


def ways(counts):
    return factorial(sum(counts)) // prod(factorial(m) for m in counts)


def capacity(data):
    return prod(ways(row.values()) for row in data.values())


def boundary_profile(word):
    rotations = sorted(word[i:] + word[:i] for i in range(len(word)))
    last = "".join(row[-1] for row in rotations)
    n = len(word)
    gaps = [0] + [
        next((h for h in range(n) if a[h] != b[h]), n) for a, b in zip(rotations, rotations[1:])
    ]
    # First context length at which the preceding byte is forced for each row.
    thresholds = [0] * n
    for _, group in groupby(range(n), key=last.__getitem__):
        run = list(group)
        if run[0] > 0:
            limit = n
            for i in run:
                limit = min(limit, gaps[i])
                thresholds[i] = 1 + limit
        if run[-1] + 1 < n:
            limit = n
            for i in reversed(run):
                limit = min(limit, gaps[i + 1])
                thresholds[i] = max(thresholds[i], 1 + limit)
    return rotations, last, gaps, thresholds


def run_refinement(last, intervals):
    """Return sorted next-level intervals plus each parent's predecessor alphabet."""
    runs = [(a, len(list(group))) for a, group in groupby(last)]
    letters = sorted(set(last))
    counts = Counter(last)
    first = {}
    offset = 0
    for a in letters:
        first[a] = offset
        offset += counts[a]
    ranks = Counter()
    buckets = defaultdict(list)
    alphabets = []
    run = 0
    available = runs[run][1]
    for lo, hi in intervals:
        initial = {}
        size = hi - lo
        while size:
            a = runs[run][0]
            initial.setdefault(a, ranks[a])
            take = min(size, available)
            ranks[a] += take
            size -= take
            available -= take
            if not available:
                run += 1
                if run < len(runs):
                    available = runs[run][1]
        alphabets.append(set(initial))
        for a, start in initial.items():
            buckets[a].append((first[a] + start, first[a] + ranks[a]))
    return [interval for a in letters for interval in buckets[a]], alphabets


def profile_check(word):
    rotations, last, gaps, thresholds = boundary_profile(word)
    intervals = [(0, len(word))]
    prev_mass = len(word)
    prev_repeat_mass = len(word)
    for k in range(len(word) + 1):
        data = exits(word, k)
        left = factor_counts(word, k + 1)
        two_sided = factor_counts(word, k + 2)
        next_data = exits(word, k + 1)
        contexts = factor_counts(word, k)
        split_ratio = Fraction(1)
        bispecial = False
        bilateral = 0
        for u, row in data.items():
            pred = [au for au in left if au[1:] == u]
            table = [next_data[au] for au in pred]
            both = len(table) > 1 and len(row) > 1
            bispecial |= both
            bilateral += sum(map(len, table)) - len(table) - len(row) + 1
            split_ratio *= Fraction(prod(ways(cell.values()) for cell in table), ways(row.values()))
        assert split_ratio == Fraction(capacity(next_data), capacity(data))
        assert (split_ratio < 1) == bispecial
        assert len(two_sided) - 2 * len(left) + len(data) == bilateral
        mass = sum(contexts[u] for u in data if len(data[u]) > 1)
        repeats = sum(c for c in contexts.values() if c > 1)
        assert mass <= prev_mass and repeats <= prev_repeat_mass
        prev_mass, prev_repeat_mass = mass, repeats
        next_intervals, alphabets = run_refinement(last, intervals)
        direct_intervals = []
        inside = 0
        for _, group in groupby(range(len(word)), key=lambda i: rotations[i][:k]):
            rows = list(group)
            direct_intervals.append((rows[0], rows[-1] + 1))
            preceding = {last[i] for i in rows}
            assert preceding == alphabets[len(direct_intervals) - 1]
            forced = len(preceding) == 1
            assert all((thresholds[i] <= k) == forced for i in rows)
            inside += sum(last[j] != last[j - 1] for j in rows[1:])
        assert direct_intervals == intervals
        intervals = next_intervals
        census = sum(last[j] != last[j - 1] and gaps[j] >= k for j in range(1, len(word)))
        assert inside == census and len(left) - len(contexts) <= inside


def determinant(matrix):
    """Exact elimination, including singular matrices and the empty minor."""
    data = [[Fraction(x) for x in row] for row in matrix]
    value = Fraction(1)
    for i in range(len(data)):
        pivot = next((r for r in range(i, len(data)) if data[r][i]), None)
        if pivot is None:
            return 0
        if pivot != i:
            data[i], data[pivot] = data[pivot], data[i]
            value = -value
        value *= data[i][i]
        for r in range(i + 1, len(data)):
            mult = data[r][i] / data[i][i]
            for c in range(i + 1, len(data)):
                data[r][c] -= mult * data[i][c]
    assert value.denominator == 1
    return value.numerator


def rooted_count(edges, root):
    data = defaultdict(Counter)
    for edge, count in edges:
        data[edge[:-1]][edge[1:]] += count
    minor = []
    others = sorted(set(data) - {root})
    for u in others:
        degree = sum(data[u].values())
        minor.append([degree * (u == v) - data[u][v] for v in others])
    number = Fraction(
        capacity(data) * determinant(minor), prod(sum(data[u].values()) for u in others)
    )
    assert number.denominator == 1
    return number.numerator


def labelled_matchings(word, k):
    """Enumerate edge-copy matchings independently of both trees and exit queues."""
    n = len(word)
    text = word * (2 + (k + 1) // n)
    edges = [text[i : i + k + 1] for i in range(n)]
    incoming, outgoing = defaultdict(list), defaultdict(list)
    for i, e in enumerate(edges):
        incoming[e[1:]].append(i)
        outgoing[e[:-1]].append(i)
    vertices = sorted(incoming)
    universe = single = 0
    for orders in product(*(permutations(outgoing[v]) for v in vertices)):
        succ = {}
        for v, order in zip(vertices, orders):
            succ.update(zip(incoming[v], order))
        seen = set()
        e = 0
        while e not in seen:
            seen.add(e)
            e = succ[e]
        universe += 1
        single += len(seen) == n
    counts = tuple(sorted(Counter(edges).items()))
    root = vertices[0]
    proportion = Fraction(
        rooted_count(counts, root), capacity(exits(word, k)) * len(outgoing[root])
    )
    assert Fraction(single, universe) == proportion
    return single, universe


def main():
    for alphabet, limit in [("ab", 9), ("abc", 6)]:
        word_count = neck_count = order_count = type_count = 0
        for n in range(1, limit + 1):
            counts = Counter()
            necklaces = set()
            for letters in product(alphabet, repeat=n):
                word = "".join(letters)
                word_count += 1
                representative = min(word[i:] + word[:i] for i in range(n))
                if representative not in necklaces:
                    necklaces.add(representative)
                    neck_count += 1
                    order_count += n + 1
                    profile_check(representative)
                for k in range(1, n + 1):
                    counts[(tuple(sorted(factor_counts(word, k + 1).items())), word[:k])] += 1
            for (edges, root), actual in counts.items():
                assert rooted_count(edges, root) == actual
            type_count += len(counts)
        print(
            alphabet,
            limit,
            "linear words",
            word_count,
            "necklaces",
            neck_count,
            "profile/order pairs",
            order_count,
            "rooted types",
            type_count,
        )
    for word in ["aabb", "abab", "abacbc", "aaaaab"]:
        for k in [1, 2]:
            print(word, "k", k, "one circuit/labelled matchings", *labelled_matchings(word, k))
    word = "aaababbb"
    rotations, last, gaps, thresholds = boundary_profile(word)
    print(word, "L", last, "LCP", gaps[1:], "forcing lengths", thresholds)
    for k in range(4):
        data = exits(word, k)
        print(
            "k",
            k,
            "contexts",
            len(data),
            "right special",
            sum(len(r) > 1 for r in data.values()),
            "mass",
            sum(sum(r.values()) for r in data.values() if len(r) > 1),
            "U",
            capacity(data),
        )


if __name__ == "__main__":
    main()
