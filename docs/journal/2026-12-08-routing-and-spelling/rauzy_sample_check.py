"""Check batched integral Rauzy induction and weighted samples on single LF cycles.

The direct suffix sorts and walks are oracles. The induction consumes band
lengths, two band orders and one action per band. It stores concatenations
and powers as a grammar. Queries on that grammar skip whole return words.
"""

from dataclasses import dataclass
from itertools import groupby, product
from random import Random


@dataclass(eq=False)
class Word:
    size: int
    marks: int
    action: tuple
    left: object = None
    right: object = None
    delta: int = 0


def join(a, b):
    action = []
    for state, gain in a.action:
        end, more = b.action[state]
        action.append((end, gain + more))
    return Word(a.size + b.size, a.marks | b.marks, tuple(action), a, b, a.delta + b.delta)


def power(word, count):
    result = None
    while count:
        if count & 1:
            result = word if result is None else join(result, word)
        count //= 2
        if count:
            word = join(word, word)
    return result


def locate(word, mark):
    assert word.marks & mark
    index = 0
    while word.left is not None:
        if word.left.marks & mark:
            assert not word.right.marks & mark
            word = word.left
        else:
            index += word.left.size
            word = word.right
    return index


def pieces(word, start, stop):
    """Yield complete grammar nodes covering a half-open slice."""
    stack = [(word, 0)]
    while stack:
        node, pos = stack.pop()
        if pos >= stop or pos + node.size <= start:
            continue
        if start <= pos and pos + node.size <= stop:
            yield node
        else:
            stack.append((node.right, pos + node.left.size))
            stack.append((node.left, pos))


def cyclic_slice(word, anchor, start, size):
    pos = (anchor + start) % word.size
    end = pos + size
    yield from pieces(word, pos, min(end, word.size))
    if end > word.size:
        yield from pieces(word, 0, end - word.size)


def action(nodes, state=0):
    gain = 0
    for node in nodes:
        state, extra = node.action[state]
        gain += extra
    return state, gain


def discover(root, anchor, anchor_row, positions, ordinary, missing):
    """Discover extra weighted gaps from ordinary forward chain starts."""
    n = root.size
    cache = {}

    def unequal(node, s, t):
        if s == t:
            return False
        key = node, s, t
        if key not in cache:
            if node.left is None:
                cache[key] = node.action[s][1] != node.action[t][1]
            else:
                a, b = node.left, node.right
                cache[key] = unequal(a, s, t) or unequal(b, a.action[s][0], a.action[t][0])
        return cache[key]

    def report(node, s, t, pos):
        if unequal(node, s, t):
            if node.left is None:
                yield pos
            else:
                a, b = node.left, node.right
                yield from report(a, s, t, pos)
                yield from report(b, a.action[s][0], a.action[t][0], pos + a.size)

    def slice_at(p, count):
        return cyclic_slice(root, anchor, p, count)

    def row_at(pos):
        return anchor_row + sum(node.delta for node in slice_at(0, pos))

    starts = {positions[i]: i for i in ordinary}
    breaks = sorted([*starts, positions[missing]])
    samples = {}
    for j, p in enumerate(breaks):
        if p not in starts:
            continue
        q = positions[starts[p] + 1]
        vertex_count = (breaks[(j + 1) % len(breaks)] - p) % n
        remaining = vertex_count - 1
        while remaining > 0:
            # The physical decoder restarts at text coordinate zero.
            size = min(remaining, n - p, n - q)
            s = action(slice_at(0, p))[0]
            t = action(slice_at(0, q))[0]
            seen = 0
            for node in slice_at(p, size):
                for step in report(node, s, t, seen):
                    dest = (p + step + 1) % n
                    gap = row_at(dest)
                    assert gap not in samples
                    samples[gap] = (dest, action(slice_at(0, dest))[1])
                s, t = node.action[s][0], node.action[t][0]
                seen += node.size
            assert seen == size
            remaining -= size
            p, q = (p + size) % n, (q + size) % n
    return samples


def induce(lengths, top, bottom, words):
    lengths, top, bottom, words = map(list, (lengths, top, bottom, words))
    phases = ties = rotations = 0
    while len(top) > 1:
        alpha, beta = top[-1], bottom[-1]
        assert alpha != beta, "the exchange must be a single cycle"
        if lengths[alpha] == lengths[beta]:
            # Top alpha disappears. The orbit from beta reads beta then alpha.
            top.pop()
            bottom.pop()
            bottom[bottom.index(alpha)] = beta
            words[beta] = join(words[beta], words[alpha])
            ties += 1
            continue
        top_wins = lengths[alpha] > lengths[beta]
        winner = alpha if top_wins else beta
        order = bottom if top_wins else top
        tail = order.index(winner) + 1
        mass = sum(lengths[x] for x in order[tail:])
        count = (lengths[winner] - 1) // mass
        phases += 1
        if count:
            block = power(words[winner], count)
            for loser in order[tail:]:
                if top_wins:
                    words[loser] = join(words[loser], block)
                else:
                    words[loser] = join(block, words[loser])
            lengths[winner] -= count * mass
            rotations += count
        while lengths[winner] > lengths[order[-1]]:
            loser = order.pop()
            order.insert(tail, loser)
            lengths[winner] -= lengths[loser]
            if top_wins:
                words[loser] = join(words[loser], words[winner])
            else:
                words[loser] = join(words[winner], words[loser])
    assert lengths[top[0]] == 1
    return words[top[0]], (phases, ties, rotations)


def state_table(alphabet):
    # state 0 is fresh, state 1 is pending, others are literal streaks.
    states = [None, 'pending'] + [(x, j) for x in alphabet if x >= 0 for j in (1, 2, 3)]
    table = {}
    for x in alphabet:
        action = []
        for s in states:
            if x < 0:
                action.append((0, 0))
            elif s == 'pending':
                action.append((0, x))
            elif s == (x, 3):
                action.append((1, 1))
            else:
                j = s[1] + 1 if s is not None and s[0] == x else 1
                action.append((states.index((x, j)), 1))
        table[x] = tuple(action)
    return table


def psi_bands(records, mark_bits):
    """Invert LF using only ordered (letter, L-row, width) runs and row marks."""
    n = sum(width for _, _, width in records)
    extra = sorted({c for m in mark_bits for c in (m, m + 1) if 0 < c < n})
    actions = state_table(sorted({letter for letter, _, _ in records}))
    lengths, words, destinations = [], [], []
    source = cut = 0
    for x, dest, width in sorted(records, key=lambda run: run[0]):
        stop = source + width
        lo = source
        while cut < len(extra) and extra[cut] <= source:
            cut += 1
        while lo < stop:
            hi = min(stop, extra[cut]) if cut < len(extra) else stop
            if hi < stop:
                cut += 1
            lengths.append(hi - lo)
            destinations.append(dest + lo - source)
            words.append(Word(1, mark_bits.get(lo, 0),
                              actions[x], delta=dest - source))
            lo = hi
        source = stop
    top = list(range(len(words)))
    bottom = sorted(top, key=destinations.__getitem__)
    return lengths, top, bottom, words


def check(text, marked, sentinel):
    if sentinel:
        text = text + (-1,)
    n = len(text)
    rotations = [text[p:] + text[:p] for p in range(n)]
    if len(set(rotations)) != n:
        return 0, 0
    sa = sorted(range(n), key=rotations.__getitem__)
    isa = [0] * n
    for x, p in enumerate(sa):
        isa[p] = x
    # Build the compressed input fixture. Only the comparison oracle below
    # uses the suffix array from here on. The decoder gets the primary row.
    primary = isa[0]
    bwt = [text[(p - 1) % n] for p in sa]
    records = []
    pos = 0
    for letter, group in groupby(bwt):
        width = sum(1 for _ in group)
        records.append((letter, pos, width))
        pos += width
    ordinary = [start + width - 1 for _, start, width in records[:-1]]
    marks = set(marked) | {primary, n - 1} | set(ordinary) | {i + 1 for i in ordinary}
    mark_bits = {x: 1 << j for j, x in enumerate(sorted(marks))}
    root, _ = induce(*psi_bands(records, mark_bits))
    assert root.size == n
    anchor = locate(root, mark_bits[primary])

    # Direct forward RLE1, with a fresh state at the primary index.
    offsets = [0]
    last, streak = None, 0
    for x in text:
        if x < 0 or streak == 4:
            gain = max(x, 0)
            last, streak = None, 0
        else:
            gain = 1
            streak = streak + 1 if x == last else 1
            last = x
        offsets.append(offsets[-1] + gain)
    positions = {}
    for x in marks:
        pos = (locate(root, mark_bits[x]) - anchor) % n
        positions[x] = pos
        _, gain = action(cyclic_slice(root, anchor, 0, pos))
        assert pos == sa[x] and gain == offsets[pos]
    found = discover(root, anchor, primary, positions, ordinary, n - 1)
    expected = {}
    for i in range(n - 1):
        p, q = (sa[i] - 1) % n, (sa[i + 1] - 1) % n
        if text[p] == text[q] and offsets[p + 1] - offsets[p] != offsets[q + 1] - offsets[q]:
            expected[i] = (sa[i], offsets[sa[i]])
    assert found == expected
    return len(marks), len(found)


def rotation_case(a, b):
    leaf = Word(1, 0, ((0, 1),))
    root, stats = induce([a, b], [0, 1], [1, 0], [leaf, leaf])
    assert root.size == a + b
    return stats


def spliced_rotors(k, a, b):
    # Start with k disjoint, coprime rotations of length a+b. Splice their
    # single-point P edges in a ring. Confirm the resulting exchange is cyclic.
    lengths = [size for _ in range(k) for size in (b, 1, a - 1)]
    top = list(range(3 * k))
    bottom = [band for j in range(k)
              for band in (3 * ((j - 1) % k) + 1, 3 * j + 2, 3 * j)]
    perm = []
    pos, images = 0, {}
    for band in bottom:
        images[band] = pos
        pos += lengths[band]
    for band in top:
        start = images[band]
        perm.extend(range(start, start + lengths[band]))
    x, visited = 0, set()
    while x not in visited:
        visited.add(x)
        x = perm[x]
    assert x == 0 and len(visited) == len(perm)
    leaf = Word(1, 0, ((0, 1),))
    root, stats = induce(lengths, top, bottom, [leaf] * len(top))
    assert root.size == len(perm)
    return stats[0]


def main():
    rng = Random(20261208)
    samples = cases = extras = 0
    for size in range(1, 9):
        for text in product((2, 9), repeat=size):
            for sentinel in (False, True):
                n = size + int(sentinel)
                c, hits = check(text, {0, n - 1, rng.randrange(n)}, sentinel)
                extras += hits
                samples += c
                cases += c > 0
    for _ in range(300):
        text = tuple(x for _ in range(rng.randrange(1, 8))
                     for x in [rng.choice((0, 1, 3, 9))] * rng.randrange(1, 13))
        n = len(text) + 1
        c, hits = check(text, set(rng.choices(range(n), k=7)), True)
        samples += c
        extras += hits
        cases += 1
    print(f'{cases} exchanges, {samples} anchored SA/decoded-offset samples verified')
    assert extras > 0
    print(f'{extras} additional weighted gaps and samples discovered')
    for a, b in [(55, 89), (6765, 10946), (1, 10**12)]:
        phases, ties, rotations = rotation_case(a, b)
        print(f'({a}, {b}): {phases} strict phases, {ties} ties, {rotations} full loser rotations')
    for a, b in [(8, 13), (55, 89), (377, 610)]:
        counts = [spliced_rotors(k, a, b) for k in (1, 4)]
        print(f'rotors ({a}, {b}) for k=1,4: {counts} strict phases')


if __name__ == '__main__':
    main()
