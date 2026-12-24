"""Two exact first-occurrence-tape witnesses for the unbundled right-end grammar.

Pure Python 3. All symbols are original bytes in the fixed-alphabet family.
"""

from itertools import groupby


def rotation_order(text):
    n = len(text)
    ranks = list(text)
    width = 1
    while True:
        keys = [(ranks[i], ranks[(i + width) % n]) for i in range(n)]
        order = sorted(range(n), key=keys.__getitem__)
        rank = 0
        for i, pos in enumerate(order):
            if i and keys[pos] != keys[order[i - 1]]:
                rank += 1
            ranks[pos] = rank
        if rank == n - 1:
            return order
        width *= 2
        assert width < 2 * n, "witness must be primitive"


def grammar(last):
    labels, widths = [], []
    for symbol, run in groupby(last):
        labels.append(symbol)
        widths.append(sum(1 for _ in run))
    original_widths = widths.copy()
    bottom = list(range(len(labels)))
    top = sorted(bottom, key=labels.__getitem__)
    word = bottom.copy()
    rules = [None] * len(labels)
    while top[-1] != bottom[-1]:
        a, z = top[-1], bottom[-1]
        new_word = len(rules)
        rules.append((word[z], word[a]))
        if widths[a] > widths[z]:
            widths[a] -= widths[z]
            word[z] = new_word
            bottom.pop()
            bottom.insert(bottom.index(a) + 1, z)
        elif widths[a] < widths[z]:
            widths[z] -= widths[a]
            word[a] = new_word
            top.pop()
            top.insert(top.index(z) + 1, a)
        else:
            top.pop()
            bottom.pop()
            bottom[bottom.index(a)] = z
            word[z] = new_word
    assert len(top) == len(bottom) == 1
    return labels, original_widths, rules, word[top[0]]


def check_frontier(text, w, period_family):
    order = rotation_order(text)
    source, dest = 1, len(w) + 2
    assert abs(order.index(source) - order.index(dest)) == 1
    assert text[source : source + len(w)] == text[dest : dest + len(w)] == w
    assert source + len(w) < dest
    n = len(text)
    assert text[source - 1] != text[dest - 1]
    assert text[(source + len(w)) % n] != text[(dest + len(w)) % n]
    labels, widths, rules, root = grammar([text[(i - 1) % n] for i in order])
    lengths = [1] * len(labels)
    for left, right in rules[len(labels) :]:
        lengths.append(lengths[left] + lengths[right])
    seen, events, decoded = {}, [], []
    pending = [root]
    while pending:
        key = pending.pop()
        p = len(decoded)
        if key in seen:
            loc = seen[key]
            assert loc + lengths[key] <= p
            decoded.extend(decoded[loc : loc + lengths[key]])
            events.append((p, p + lengths[key], key, loc))
        elif rules[key] is None:
            decoded.append(labels[key])
            events.append((p, p + 1, key, None))
        else:
            left, right = rules[key]
            pending.extend((right, left))
        seen.setdefault(key, p)
    assert decoded == text

    def relative(start):
        return [
            (a - start, b - start, key, loc)
            for a, b, key, loc in events
            if start <= a < b <= start + len(w)
        ]

    first, second = relative(source), relative(dest)
    aligned = {x[:3] for x in first} & {x[:3] for x in second}
    earlier_ids = {k for a, b, k, loc in events if b <= dest}
    if period_family:
        j = len(w) // 4
        assert labels == [1, 2, 1, 3, 0, 1, 2, 1]
        assert widths == [1, 2 * j - 1, j - 1, 1, 1, j - 1, 2 * j + 1, 2 * j + 1]
        assert rules[8:18] == [
            (7, 3),
            (7, 6),
            (9, 6),
            (9, 1),
            (10, 8),
            (5, 12),
            (5, 11),
            (4, 11),
            (13, 11),
            (2, 11),
        ]
        assert len(first) == j + 6 and len(second) == j + 2
        assert aligned == {(4, 7, 11)}
        assert 17 not in earlier_ids
        repeated = [x for x in second if x[2] == 17]
        assert len(repeated) == j - 2 and len({x[3] for x in repeated}) == 1
        middle = [(14, 16)] + [(14, v) for v in range(18, 18 + j - 3)]
        assert rules[18 : 18 + j - 2] == middle
    else:
        m = len(w) // 2
        assert len(first) == 2 * m and all(b - a == 1 for a, b, k, loc in first)
        assert len(second) == m + 1
        assert sum(b - a for a, b, k in aligned) == 1
        missing = second[1:-1]
        assert len({k for a, b, k, loc in missing}) == m - 1
        assert all(b - a == 2 and k not in earlier_ids for a, b, k, loc in missing)


if __name__ == "__main__":
    for m in list(range(2, 128)) + [255, 511]:
        w = [x for j in range(1, m + 1) for x in (2 * j, 2 * j - 1)]
        check_frontier([0] + w + [2 * m + 1] + w, w, False)
    for j in list(range(3, 130)) + [255, 512, 1024, 2048]:
        w = [1, 2, 2, 1] * j
        check_frontier([0] + w + [3] + w, w, True)
    print("128 distinct-bigram cases, 131 four-symbol cases, all passed")
