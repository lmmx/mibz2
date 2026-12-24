"""Verify packed context-ring construction with largest-prefix representatives.

The bytewise arrays are independent correctness oracles. Rules have positive
encoded lengths. The ordered root occurrences are the intermark words.
"""

from itertools import accumulate
from random import Random


def construct(rules, roots, bound):
    lengths = []
    for rule in rules:
        tag = rule[0]
        if tag == "letter":
            length = 1
        elif tag == "pair":
            length = lengths[rule[1]] + lengths[rule[2]]
        else:
            length = lengths[rule[1]] * rule[2]
        lengths.append(length)

    def child_prefixes(i, width):
        tag, *args = rules[i]
        if tag == "letter":
            return
        child = args[0]
        first = min(width, lengths[child])
        yield child, first, 0
        if tag == "pair" and width > first:
            yield args[1], width - first, first

    root_widths = [min(lengths[i], bound) for i in roots]
    offsets = list(accumulate(root_widths, initial=0))
    root_slots = list(zip(roots, root_widths, offsets))
    demand = [0] * len(rules)
    for i, width, _ in root_slots:
        demand[i] = max(demand[i], width)
    for i in reversed(range(len(rules))):
        if demand[i]:
            for child, width, _ in child_prefixes(i, demand[i]):
                demand[child] = max(demand[child], width)

    owner = [None] * len(rules)

    def offer(i, width, destination):
        if owner[i] is None and width == demand[i]:
            owner[i] = destination

    for i, width, destination in root_slots:
        offer(i, width, destination)
    for i in reversed(range(len(rules))):
        if demand[i]:
            assert owner[i] is not None
            for child, width, relative in child_prefixes(i, demand[i]):
                offer(child, width, owner[i] + relative)

    out = [None] * offsets[-1]
    touched = later_sources = 0

    def write(destination, data):
        nonlocal touched
        assert data and None not in data
        assert all(old is None for old in out[destination : destination + len(data)])
        out[destination : destination + len(data)] = data
        touched += len(data)

    def supply(i, width, destination):
        nonlocal later_sources
        source = owner[i]
        if source != destination:
            assert source + width <= destination or destination + width <= source
            write(destination, out[source : source + width])
            later_sources += source > destination

    for i, rule in enumerate(rules):
        if not demand[i]:
            continue
        start = owner[i]
        if rule[0] == "letter":
            write(start, [rule[1]])
        else:
            for child, width, relative in child_prefixes(i, demand[i]):
                supply(child, width, start + relative)
            if rule[0] == "power" and demand[i] > lengths[rule[1]]:
                period = lengths[rule[1]]
                write(start + period, [out[start + j % period] for j in range(demand[i] - period)])
    for i, width, destination in root_slots:
        supply(i, width, destination)
    assert touched == len(out) and None not in out
    return bytes(out), offsets[:-1], later_sources


def test(rng):
    rules = [("letter", i) for i in range(3)]
    words = [bytes([i]) for i in range(3)]
    for _ in range(rng.randint(6, 30)):
        i, j = rng.choices(range(len(rules)), k=2)
        if rng.randrange(3):
            rule = ("pair", i, j)
            word = words[i] + words[j]
        else:
            exponent = rng.randint(2, 9)
            rule = ("power", i, exponent)
            word = words[i] * exponent
        if len(word) <= 300:
            rules.append(rule)
            words.append(word)
    roots = rng.choices(range(len(rules)), k=rng.randint(1, 20))
    intervals = [words[i] for i in roots]
    text = b"".join(intervals)
    n = len(text)
    bound = rng.randint(1, min(64, n))
    ring, starts, later = construct(rules, roots, bound)
    assert ring == b"".join(word[:bound] for word in intervals)
    doubled = ring + ring[: bound - 1]
    cyclic = text + text[: bound - 1]
    for p, s in zip(accumulate(map(len, intervals), initial=0), starts):
        assert cyclic[p : p + bound] == doubled[s : s + bound]
    return len(roots), len(ring), later


if __name__ == "__main__":
    rng = Random(88812511)
    counts = [0, 0, 0]
    cases = 5000
    for _ in range(cases):
        for j, x in enumerate(test(rng)):
            counts[j] += x
    assert counts[-1] > 0
    print(
        f"{cases:,} forests, {counts[0]:,} windows, {counts[1]:,} ring bytes written once, "
        f"{counts[2]:,} copies from later ring addresses; all checks pass"
    )
