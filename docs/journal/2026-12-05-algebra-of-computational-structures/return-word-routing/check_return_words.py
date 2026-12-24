"""Finite audit of byte-word prefix routing on an arbitrary section of stable LF."""

from collections import Counter, defaultdict
from itertools import product


def reference(last, section):
    """Construct every first return by explicit forward steps (oracle only)."""
    forward = sorted(range(len(last)), key=last.__getitem__)
    local = {row: i for i, row in enumerate(section)}
    outgoing = []
    ends = []
    incoming = [None] * len(section)
    for start in section:
        row = start
        word = []
        while True:
            row = forward[row]
            word.append(last[row])
            if row in local:
                break
        word = bytes(word)
        outgoing.append(word)
        ends.append(local[row])
        assert incoming[local[row]] is None
        incoming[local[row]] = word
    return outgoing, incoming, ends


def encode(outgoing, incoming):
    """The encoder sees outgoing words in source order, not just their counts."""
    sizes = Counter()
    children = defaultdict(set)
    destinations = defaultdict(list)
    for i, word in enumerate(incoming):
        destinations[word].append(i)
        for d, byte in enumerate(word):
            sizes[word[: d + 1]] += 1
            children[word[:d]].add(byte)
    mixed = destinations.keys() & children.keys()
    masks = {p: [] for p in mixed}
    for word in outgoing:
        for d in range(1, len(word) + 1):
            p = word[:d]
            if p in mixed:
                masks[p].append(p == word)
    return sizes, children, destinations, masks


def decode(i, sizes, children, destinations, masks):
    """Navigate without outgoing words. Python ranks are deliberately scalar."""
    p = b""
    while True:
        if p in masks:
            stop = masks[p][i]
            before = sum(masks[p][:i])
            if stop:
                return p, destinations[p][before]
            i -= before
        elif p in destinations:
            return p, destinations[p][i]
        for b in sorted(children[p]):
            child = p + bytes([b])
            if i < sizes[child]:
                p = child
                break
            i -= sizes[child]
        else:
            raise AssertionError("rank outside child populations")


def prefixes(incoming, limit):
    """Sorted source-row futures; grow the guaranteed prefix one byte per pass."""
    current = [b""] * len(incoming)
    for width in range(1, limit + 1):
        extended = ((word + tail)[:width] for word, tail in zip(incoming, current))
        current = sorted(extended)
    return current


def necklace_phase(future, bound):
    period = next(k for k in range(1, bound + 1) if future[k:] == future[:-k])
    start = future[:period]
    rotations = [start[k:] + start[:k] for k in range(period)]
    canonical = min(rotations)
    phase = (-rotations.index(canonical)) % period
    return canonical, phase


def recover_links(incoming, future):
    """Peel complete equal-necklace copies after finite-prefix identification."""
    bound = sum(map(len, incoming))
    queues_by_necklace = defaultdict(lambda: defaultdict(list))
    for row, stream in enumerate(future):
        necklace, phase = necklace_phase(stream, bound)
        queues_by_necklace[necklace][phase].append(row)

    ends = [None] * len(incoming)
    for necklace, queues in queues_by_necklace.items():
        while queues:
            # Each front points to the phase of its immediately preceding anchor.
            before = {p: (p - len(incoming[q[0]])) % len(necklace) for p, q in queues.items()}
            p = next(iter(before))
            seen = set()
            while p not in seen:
                seen.add(p)
                p = before[p]
            # Only the cycle (not the tail leading to it) belongs to one copy.
            cycle = []
            start = p
            while True:
                cycle.append(p)
                ends[queues[before[p]][0]] = queues[p][0]
                p = before[p]
                if p == start:
                    break
            for p in cycle:
                queues[p].pop(0)
                if not queues[p]:
                    del queues[p]
    return ends


def reference_prefixes(last, section, width):
    forward = sorted(range(len(last)), key=last.__getitem__)
    expected = []
    for j in section:
        word = bytearray()
        for _ in range(width):
            j = forward[j]
            word.append(last[j])
        expected.append(bytes(word))
    return expected


def audit(last, section):
    out, inc, ends = reference(last, section)
    layout = encode(out, inc)
    assert [decode(i, *layout) for i in range(len(out))] == list(zip(out, ends))
    width = 2 * sum(map(len, inc)) + 1
    future = prefixes(inc, width)
    assert future == reference_prefixes(last, section, width)
    assert recover_links(inc, future) == ends
    return len(layout[-1]), sum(map(len, layout[-1].values()))


def main():
    total = Counter()
    for alphabet, max_n in ((2, 7), (3, 5)):
        for n in range(1, max_n + 1):
            for last in product(range(alphabet), repeat=n):
                for mask in range(1, 1 << n):
                    section = [i for i in range(n) if mask & (1 << i)]
                    mixed_nodes, mixed_bits = audit(last, section)
                    total.update(
                        sections=1,
                        starts=len(section),
                        mixed_nodes=mixed_nodes,
                        mixed_bits=mixed_bits,
                    )
    last = b"101" + b"0" * 17
    section = [0, 1, 2, 4]
    out, inc, ends = reference(last, section)
    assert out == [b"0", b"0" * 9 + b"1", b"0", b"0" * 7 + b"1"]
    assert ends == [1, 2, 3, 0]
    assert encode(out, inc)[3] == {b"0": [True, False, True, False]}
    audit(last, section)
    # Equal infinite strings. A stable endpoint-rank tie break loses the row.
    ties = b"bbaa"
    cut = [0, 1, 2]
    out_t, inc_t, ends_t = reference(ties, cut)
    assert out_t == [b"a", b"ab", b"b"] and inc_t == [b"b", b"ab", b"a"]
    assert ends_t == [2, 1, 0]
    future = prefixes(inc_t, 12)
    keys = [(word + tail)[:12] for word, tail in zip(inc_t, future)]
    assert keys[1] == keys[2] == b"ab" * 6
    assert sorted(range(3), key=keys.__getitem__) == [1, 2, 0]
    audit(ties, cut)
    print(dict(total))
    print("Open limit 16 witness", out, inc, ends)


if __name__ == "__main__":
    main()
