"""Reference checks for localisation of weighted LF-chain corrections.

Run with Python 3.10+. Exhaustive abstract paths test the graph lemma.
Seeded transducers test reconstruction from the restricted common text.
Suffix sorting independently checks the constant-run Fibonacci family.
"""
from bisect import bisect_right
from itertools import groupby, product
from random import Random


def covered_components(path, gains):
    """Union of edge intervals [i,j) that return to their starting state
    and contain a nonzero edge. Return half-open, disjoint components.
    """
    length = len(gains)
    prefix = [0]
    for gain in gains:
        prefix.append(prefix[-1] + (gain != 0))
    changes = [0] * (length + 1)
    for end in range(1, length + 1):
        for start in range(end):
            if path[start] == path[end] and prefix[start] != prefix[end]:
                changes[start] += 1
                changes[end] -= 1
    degree = 0
    intervals = []
    start = None
    for i, delta in enumerate(changes):
        degree += delta
        if degree and start is None:
            start = i
        elif not degree and start is not None:
            intervals.append((start, i))
            start = None
    return intervals


def check_partition(path, gains):
    components = covered_components(path, gains)
    covered = {i for lo, hi in components for i in range(lo, hi)}
    # A vertex's first-to-last span contains every closed interval it anchors.
    # Compute this description independently of the all-intervals oracle.
    spans = {}
    for i, vertex in enumerate(path):
        first = spans[vertex][0] if vertex in spans else i
        spans[vertex] = (first, i)
    by_vertex = set()
    for lo, hi in spans.values():
        if any(gains[lo:hi]):
            by_vertex.update(range(lo, hi))
    assert by_vertex == covered
    exceptions = [i for i, gain in enumerate(gains) if gain and i not in covered]
    vertices = len(set(path))
    assert len(components) <= vertices and len(exceptions) < vertices
    for i in exceptions:
        assert set(path[:i + 1]).isdisjoint(path[i + 1:])
    return components, exceptions


class Grammar:
    """A balanced grammar for one compacted text and its state/length action."""
    def __init__(self, word, trans):
        self.nodes = []
        interned = {}

        def build(lo, hi):
            if hi - lo == 1:
                letter = word[lo]
                key = (letter,)
                act = trans[letter]
                left = right = None
            else:
                mid = (lo + hi) // 2
                left = build(lo, mid)
                right = build(mid, hi)
                key = (left, right)
                a = self.nodes[left][3]
                b = self.nodes[right][3]
                act = tuple((b[t][0], x + b[t][1]) for t, x in a)
            if key not in interned:
                interned[key] = len(self.nodes)
                self.nodes.append((hi - lo, left, right, act))
            return interned[key]

        self.root = build(0, len(word)) if word else None

    def weight(self, lo, hi, state):
        if lo == hi:
            return 0
        total = 0
        stack = [(self.root, 0)]
        while stack:
            node, pos = stack.pop()
            length, left, right, action = self.nodes[node]
            if hi <= pos or pos + length <= lo:
                continue
            if lo <= pos and pos + length <= hi:
                state, gain = action[state]
                total += gain
            else:
                stack.append((right, pos + self.nodes[left][0]))
                stack.append((left, pos))
        return total


def check_trace(word, trans, pair):
    path, gains, offsets = [pair], [], [0]
    for letter in word:
        s, t = path[-1]
        s, x = trans[letter][s]
        t, y = trans[letter][t]
        path.append((s, t))
        gains.append(y - x)
        offsets.append(offsets[-1] + y - x)
    components, exceptions = check_partition(path, gains)
    compact = []
    records = []  # start, end, base correction, compact position, entering pair
    for lo, hi in components:
        records.append((lo, hi, offsets[lo], len(compact), path[lo]))
        compact.extend(word[lo:hi])
    grammar = Grammar(compact, trans)
    # These constant records suffice between components, including all exceptions.
    constants = {0: 0}
    for _, hi in components:
        constants[hi] = offsets[hi]
    for i in exceptions:
        constants[i + 1] = offsets[i + 1]
    starts = sorted(constants)
    for j, direct in enumerate(offsets):
        value = constants[starts[bisect_right(starts, j) - 1]]
        for lo, hi, base, k, (s, t) in records:
            if lo <= j < hi:
                end = k + j - lo
                value = base + grammar.weight(k, end, t) - grammar.weight(k, end, s)
                break
        assert value == direct
    return len(offsets)


def fibonacci_counterexample(u, v):
    """Change one a to $ in the two-run cyclic BWT b^u a^v; use its doubled text."""
    m = u + v
    ordinary_bwt = 'b' * u + '$' + 'a' * (v - 1)
    n_inv = pow(v, -1, m)
    base_sa = [(u - j) * n_inv % m for j in range(m)]
    decoded = [''] * m
    for j, p in enumerate(base_sa):
        decoded[(p - 1) % m] = ordinary_bwt[j]
    base = ''.join(decoded)
    assert base.endswith('$')
    assert sorted(range(m), key=lambda i: base[i:]) == base_sa
    segment = base[:-1]
    # Directly disallow fourth powers on the practical checker sizes.
    for period in range(1, len(segment) // 4 + 1):
        consecutive = 0
        for i in range(len(segment) - period):
            consecutive = consecutive + 1 if segment[i] == segment[i + period] else 0
            assert consecutive < 3 * period
    text = segment + '#' + segment + '$'
    # Python orders '#' before '$'; remap so that $ < # < a < b.
    data = bytes({'$': 0, '#': 1, 'a': 2, 'b': 3}[c] for c in text)
    sa = sorted(range(2 * m), key=lambda p: data[p:])
    assert sa == [pos for p in base_sa for pos in (p + m, p)]
    bwt = ''.join(text[p - 1] for p in sa)
    assert bwt == 'b' * (2 * u) + '#$' + 'a' * (2 * v - 2)
    assert sum(1 for _ in groupby(bwt)) == 4
    offsets = [0]
    seen = False
    for letter in text:
        offsets.append(offsets[-1] + 1 + seen)
        seen |= letter == '#'
    for p, actual in enumerate(offsets):
        assert actual == p + max(0, p - m)
    assert all(offsets[m+i+1]-offsets[m+i]-offsets[i+1]+offsets[i] == 1
               for i in range(m - 1))
    return len(segment)


def homopolymers(word):
    return sum(sum(1 for _ in g) >= 4 for _, g in groupby(word))


def check_seam(word):
    n = len(word)
    raw = 0
    for length in (4, 5):
        count = sum(all(word[(p+j) % n] == word[p] for j in range(length))
                    for p in range(n))
        raw += count if length == 4 else -count
    if len(set(word)) == 1:
        assert raw == 0
        corrected = int(n >= 4)
    elif word[0] != word[-1]:
        corrected = raw
    else:
        prefix = next(i for i, x in enumerate(word) if x != word[0])
        suffix = next(i for i, x in enumerate(reversed(word)) if x != word[-1])
        corrected = raw - (prefix + suffix >= 4) + (prefix >= 4) + (suffix >= 4)
    assert corrected == homopolymers(word)


def cyclic_rle_counts(text):
    text = tuple(text)
    n = len(text)
    rotations = [text[i:] + text[:i] for i in range(n)]
    assert len(set(rotations)) == n
    sa = sorted(range(n), key=rotations.__getitem__)
    weights = []
    last, streak = None, 0
    for x in text:
        if streak == 4:
            weights.append(x)
            last, streak = None, 0
        else:
            weights.append(1)
            streak = streak + 1 if x == last else 1
            last = x
    assert streak != 4
    bwt = [text[i - 1] for i in sa]
    weighted = [(text[i - 1], weights[i - 1]) for i in sa]
    return (sum(1 for _ in groupby(bwt)), homopolymers(text),
            sum(1 for _ in groupby(weighted)))


def main():
    paths = 0
    for n in range(7):
        for path in product(range(3), repeat=n+1):
            for gains in product((0, 1), repeat=n):
                check_partition(path, gains)
                paths += 1
    rng = Random(20261208)
    offsets = 0
    for _ in range(1000):
        q = rng.randrange(2, 8)
        trans = [tuple((rng.randrange(q), rng.randrange(5)) for _ in range(q))
                 for _ in range(4)]
        word = rng.choices(range(4), k=rng.randrange(1, 61))
        offsets += check_trace(word, trans, tuple(rng.sample(range(q), 2)))
    lengths = [fibonacci_counterexample(u, v) for u, v in
               [(3, 5), (8, 13), (21, 34), (89, 144), (233, 377)]]
    seams = 0
    for n in range(1, 12):
        for word in product('ab', repeat=n):
            check_seam(word)
            seams += 1
    assert cyclic_rle_counts([2]*5 + [9, 17]) == (3, 1, 4)
    assert cyclic_rle_counts([2]*4 + [9, 17, 2]) == (3, 1, 3)
    print(f'{paths} abstract paths, {offsets} offsets on 1000 weighted traces')
    print(f'Fibonacci segment lengths {lengths}: r=4, modular SA and affine offsets exact')
    print(f'{seams} cyclic/linear homopolymer counts verified')


if __name__ == '__main__':
    main()
