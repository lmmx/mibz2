#!/usr/bin/env python3
"""Check interval induction against independent stable-sort inversion. No dependencies.

Run with python3 check_suffix_queues.py. Rows and cuts are zero-based.
Forward traversal emits the first-column byte at its source.
"""

from collections import Counter, deque
from functools import cmp_to_key
from itertools import product


def oracle_returns(column, retained):
    """Induce directly on any subset by a forward walk from every retained source."""
    first = bytes(sorted(column))
    forward = sorted(range(len(column)), key=column.__getitem__)
    local = {row: index for index, row in enumerate(retained)}
    labels = [None] * len(retained)
    predecessors = [None] * len(retained)
    for source in retained:
        row = source
        word = bytearray()
        while True:
            word.append(first[row])
            row = forward[row]
            if row in local:
                break
        destination = local[row]
        assert labels[destination] is None
        labels[destination] = bytes(word)
        predecessors[destination] = local[source]
    return first, forward, labels, predecessors


def build_queues(left, right, counts):
    """Use only both exterior windows and global counts; right is empty for a suffix.

    Store source/first-hop ranks as oracle instrumentation. Reverse scanning
    the right exterior obtains its LF links without reading the middle.
    """
    lower = len(left)
    upper = sum(counts.values()) - len(right)
    starts = {}
    end = 0
    for symbol, count in sorted(counts.items()):
        starts[symbol] = end
        end += count

    left_counts, right_counts = Counter(), Counter()
    exterior_lf = {}
    for row, symbol in enumerate(left):
        predecessor = starts[symbol] + left_counts[symbol]
        left_counts[symbol] += 1
        exterior_lf[row] = predecessor, symbol
    for index in reversed(range(len(right))):
        symbol = right[index]
        right_counts[symbol] += 1
        predecessor = starts[symbol] + counts[symbol] - right_counts[symbol]
        exterior_lf[upper + index] = predecessor, symbol

    exterior_next = {
        predecessor: row
        for row, (predecessor, _) in exterior_lf.items()
        if predecessor < lower or predecessor >= upper
    }
    walked = set()

    def make_queue(symbol, first_hops):
        queue = deque()
        for first_hop in first_hops:
            row = first_hop
            backwards = bytearray([symbol])
            while row in exterior_lf:
                assert row not in walked
                walked.add(row)
                row, byte = exterior_lf[row]
                backwards.append(byte)
            queue.append((bytes(reversed(backwards)), row, first_hop))
        return queue

    low, direct, high = {}, {}, {}
    for symbol in starts:
        lo = starts[symbol] + left_counts[symbol]
        hi = starts[symbol] + counts[symbol] - right_counts[symbol]
        low[symbol] = make_queue(symbol, range(lo, min(lower, hi)))
        direct[symbol] = max(0, min(upper, hi) - max(lower, lo))
        high[symbol] = make_queue(symbol, range(max(upper, lo), hi))
    return low, direct, high, exterior_next, len(walked), starts, left_counts


def induce_interval(column, lower, upper):
    # The harness reconstructs the stipulated global counts from its raw fixture.
    low, direct, high, exterior_next, walked, starts, seen = build_queues(
        column[:lower], column[upper:], Counter(column)
    )
    labels, predecessors = [], []
    exits = {}
    for destination, symbol in enumerate(column[lower:upper], lower):
        first_hop = starts[symbol] + seen[symbol]
        seen[symbol] += 1
        if low[symbol]:
            word, source, expected_hop = low[symbol].popleft()
            assert first_hop == expected_hop < lower
        elif direct[symbol]:
            assert lower <= first_hop < upper
            direct[symbol] -= 1
            word, source = bytes([symbol]), first_hop
        else:
            word, source, expected_hop = high[symbol].popleft()
            assert first_hop == expected_hop >= upper
        if first_hop < lower or first_hop >= upper:
            exits[first_hop] = destination
        labels.append(word)
        predecessors.append(source - lower)
    assert all(not (low[a] or direct[a] or high[a]) for a in starts)
    return labels, predecessors, exterior_next, exits, walked


def stable_lf(labels):
    """The end symbol 256 sorts after every byte, including byte 255."""
    order = sorted(range(len(labels)), key=lambda d: (*labels[d], 256))
    lf = [None] * len(order)
    for source, destination in enumerate(order):
        lf[destination] = source
    return lf, order


def output_from_point(first, cut, labels, residual_forward, inside_next, exits, mark):
    """Use prefix-internal successors, an exit identified in the suffix scan,
    and residual labels. A closed prefix cycle is played only to the row budget.
    """
    n = len(first)
    row = mark
    output = bytearray()
    while row < cut:
        output.append(first[row])
        if row in exits:
            row = exits[row]
            break
        row = inside_next[row]
        if row == mark:
            copies = (n + len(output) - 1) // len(output)
            return bytes((output * copies)[:n]), "closed_prefix"

    row -= cut
    while len(output) < n:
        row = residual_forward[row]
        output.extend(labels[row])
    return bytes(output[:n]), "interior_to_suffix" if mark < cut else "suffix"


def periodic_compare(u, v):
    """Compare infinite repetitions without materialising either one."""
    uv, vu = u + v, v + u
    return (uv > vu) - (uv < vu)


def check_interval_classes(column, totals):
    """Check convex word classes and a fixed comparator using every interval.

    The oracle walks each return. Compare the paid exterior-only construction
    and stable sorting by periodic words with those direct walks.
    """
    for lower in range(len(column)):
        for upper in range(lower + 1, len(column) + 1):
            _, _, labels, predecessors = oracle_returns(column, range(lower, upper))
            built, paid_lf, _, _, walked = induce_interval(column, lower, upper)
            assert built == labels and paid_lf == predecessors
            assert walked == sum(len(w) - 1 for w in labels)
            totals["interval_exterior_visits"] += walked
            source_words = [None] * len(labels)
            for destination, source in enumerate(predecessors):
                source_words[source] = labels[destination]
            first_source = {}
            for source, word in enumerate(source_words):
                first_source.setdefault(word, source)
            for word in first_source:
                for d in range(1, len(word) // 2 + 1):
                    if len(word) % d == 0:
                        assert word != word[:d] * (len(word) // d)
            ranks = [first_source[word] for word in source_words]
            assert ranks == sorted(ranks), (column, lower, upper, source_words)
            destinations = sorted(range(len(labels)), key=lambda d: first_source[labels[d]])
            assert [predecessors[d] for d in destinations] == list(range(len(labels)))
            for u, v in zip(source_words, source_words[1:]):
                if u != v:
                    assert periodic_compare(u, v) < 0
                    if u.startswith(v) or v.startswith(u):
                        totals["proper_prefix_neighbours"] += 1
            by_period = cmp_to_key(periodic_compare)
            periodic_order = sorted(range(len(labels)), key=lambda d: by_period(labels[d]))
            assert [predecessors[d] for d in periodic_order] == list(range(len(labels)))
            totals["intervals"] += 1
            totals["interval_rows"] += len(labels)


def check_column(column, totals):
    n = len(column)
    totals["columns"] += 1
    if n:
        forward = sorted(range(n), key=column.__getitem__)
        row, orbit_size = forward[0], 1
        while row != 0:
            row = forward[row]
            orbit_size += 1
        totals["multicycle_columns"] += int(orbit_size < n)
    check_interval_classes(column, totals)
    for cut in range(n + 1):
        retained = range(cut, n)
        first, forward, want_labels, want_lf = oracle_returns(column, retained)
        labels, paid_lf, inside_next, exits, walked = induce_interval(column, cut, n)
        got_lf, residual_forward = stable_lf(labels)
        assert labels == want_labels
        assert paid_lf == got_lf == want_lf
        assert walked == sum(len(word) - 1 for word in labels)
        source_words = [labels[d] for d in residual_forward]
        assert source_words == sorted(source_words, key=lambda w: (*w, 256))
        totals["cuts"] += 1
        totals["residual_rows"] += len(retained)
        totals["prefix_visits"] += walked
        totals["exceptions"] += len(exits)
        totals["split_ties"] += int(0 < cut < n and first[cut - 1] == first[cut])
        # For arbitrary columns the primary cycle length need not divide n.
        for mark in range(n):
            row = mark
            want = bytearray()
            for _ in range(n):
                want.append(first[row])
                row = forward[row]
            got, kind = output_from_point(
                first, cut, labels, residual_forward, inside_next, exits, mark
            )
            assert got == want, (column, cut, mark, got, want)
            totals[kind] += 1


def counterexamples():
    # These three forward orbits each have a single cycle.
    _, _, labels, lf = oracle_returns(b"110", [1, 2])
    assert labels == [b"1", b"10"] and lf == [1, 0]
    assert sorted(range(2), key=labels.__getitem__) == [0, 1]
    _, _, labels, lf = oracle_returns(b"1000", [1, 2])
    assert labels == [b"010", b"0"] and lf == [1, 0]
    assert stable_lf(labels)[0] != lf
    _, _, labels, lf = oracle_returns(b"10000", [0, 1, 3, 4])
    source_words = [labels[lf.index(s)] for s in range(len(lf))]
    assert source_words == [b"0", b"00", b"0", b"1"]


def shared_exterior():
    # Each exterior, global histogram and both exception queues coincide.
    a, b = b"100010", b"101000"
    lower, upper, mark = 2, 5, 2
    assert a[:lower] == b[:lower] and a[upper:] == b[upper:] and Counter(a) == Counter(b)
    low, direct, high, *_ = build_queues(a[:lower], a[upper:], Counter(a))
    assert [(byte, [w for w, _, _ in low[byte]], direct[byte],
             [w for w, _, _ in high[byte]]) for byte in sorted(low)] == [
        (ord("0"), [b"100"], 1, []), (ord("1"), [], 0, [b"01"])
    ]
    for column, expected, text in [
        (a, [b"100", b"0", b"01"], b"001100"),
        (b, [b"01", b"100", b"0"], b"010001"),
    ]:
        labels, lf, *_ = induce_interval(column, lower, upper)
        assert labels == expected
        first, forward, wanted, wanted_lf = oracle_returns(column, range(lower, upper))
        assert labels == wanted and lf == wanted_lf
        row, seen, output = mark, set(), bytearray()
        while row not in seen:
            seen.add(row)
            output.append(first[row])
            row = forward[row]
        assert row == mark and len(seen) == len(column)
        assert output == text


def main():
    shared_exterior()
    counterexamples()
    totals = Counter()
    for alphabet_size, max_length in [(2, 8), (3, 7)]:
        for n in range(max_length + 1):
            for column in product(range(alphabet_size), repeat=n):
                check_column(bytes(column), totals)
    # An actual 255 against the comparator's sentinel, and nonconsecutive names.
    for column in [bytes([255, 255, 0]), bytes([17, 255, 1, 17, 255, 1])]:
        check_column(column, totals)
    print("binary lengths 0..8, ternary lengths 0..7, two full-byte fixtures")
    for key in sorted(totals):
        print(f"{key} {totals[key]}")
    print("counterexamples 3")
    print("shared_exterior_pair 1")


if __name__ == "__main__":
    main()
