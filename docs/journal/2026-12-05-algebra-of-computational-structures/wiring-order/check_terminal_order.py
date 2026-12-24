#!/usr/bin/env python3
"""Independent small finite checks for Open wiring and whole-word FIFO emission."""

from collections import Counter
from functools import lru_cache
from itertools import combinations, product


def require(condition, message):
    if not condition:
        raise AssertionError(message)


def return_graph(last, section):
    # Stable sorting L gives FL in one-line notation, also for tied rotations.
    first = bytes(sorted(last))
    forward = sorted(range(len(last)), key=last.__getitem__)
    edges = {}
    for start in section:
        cur = start
        word = bytearray()
        while True:
            word.append(first[cur])
            cur = forward[cur]
            if cur in section:
                break
        require(word[-1] == last[cur], "wiring byte disagrees with final emitted byte")
        edges[start] = (bytes(word), cur)
    require(set(v for w, v in edges.values()) == section, "return map not bijective")
    return edges


def marked_lap(edges, mark):
    row = mark
    words = []
    while True:
        word, row = edges[row]
        words.append(word)
        if row == mark:
            return tuple(words)
        require(len(words) < len(edges), "cycle missed its starting row")


def brute_cuts(data, dictionary):
    # Enumerate cut sets, including every legal retokenization with unlimited reuse.
    n = len(data)
    all_legal = []
    for mask in range(1 << (n - 1)):
        ends = tuple(i for i in range(1, n) if mask & (1 << (i - 1))) + (n,)
        starts = (0,) + ends[:-1]
        if all(data[i:j] in dictionary for i, j in zip(starts, ends)):
            all_legal.append(ends)
    return all_legal


def matched_cuts(data, dictionary):
    # Two tests: any matching word crossing a cut, and any matching word on a
    # complete parse crossing it. Edges have strictly positive lengths.
    n = len(data)
    matches = [[] for _ in range(n + 1)]
    reachable = {0}
    for i in range(n):
        for word in dictionary:
            if data.startswith(word, i):
                j = i + len(word)
                matches[i].append(j)
                if i in reachable:
                    reachable.add(j)
    viable = {n}
    locally_forced = set(range(1, n + 1))
    exactly_forced = set(locally_forced)
    for i in reversed(range(n)):
        for j in matches[i]:
            locally_forced.difference_update(range(i + 1, j))
            if j in viable:
                viable.add(i)
                if i in reachable:
                    exactly_forced.difference_update(range(i + 1, j))
    require(n in reachable, "no parse")
    return locally_forced, exactly_forced


@lru_cache(None)
def decreasing_width(s):
    return max(
        (
            len(q)
            for k in range(1, len(s) + 1)
            for q in combinations(s, k)
            if all(a > b for a, b in zip(q, q[1:]))
        ),
        default=0,
    )


@lru_cache(None)
def check_parses(data, dictionary):
    # Grant all 256 literal bytes. Only literals present in data can match.
    dictionary = tuple(sorted(set(dictionary) | {bytes([c]) for c in data}))
    parses = brute_cuts(data, dictionary)
    local, forced = matched_cuts(data, dictionary)
    require(bool(parses), "expected native parse")
    intersection = set.intersection(*(set(cuts) for cuts in parses))
    require(local == forced == intersection, "cut certificate mismatch")
    bound = decreasing_width(tuple(data[i - 1] for i in sorted(forced)))
    for ends in parses:
        require(
            bound <= decreasing_width(tuple(data[i - 1] for i in ends)), "forced width too high"
        )
    return len(parses), tuple(sorted(forced)), bound


@lru_cache(None)
def cyclic_certificate(data, dictionary):
    n = len(data)
    # Local rule obtained by testing every candidate word at every cyclic start.
    # This even accepts a word longer than a marked lap when it matches enough
    # copies of that lap. Segment anchors play no role here.
    longest = max(map(len, dictionary))
    periodic = data * (1 + (longest + n - 1) // n)
    forced = set(range(n))
    for i in range(n):
        for word in dictionary:
            if periodic.startswith(word, i):
                forced.difference_update((i + j) % n for j in range(1, len(word)))
    # Independent circular cross-cut test with modular backward/forward reads.
    direct = {
        cut
        for cut in range(n)
        if not any(
            all(c == data[(cut - phase + k) % n] for k, c in enumerate(word))
            for word in dictionary
            for phase in range(1, len(word))
        )
    }
    require(forced == direct, "cyclic no-straddling implementation disagreement")
    # Compare with every circular factorization, allowing each dictionary word
    # repeatedly, every literal, and the first boundary at any phase. Singles
    # can never cross a cut, so the local predicate can omit literal entries.
    allowed = tuple(sorted(set(dictionary) | {bytes([c]) for c in data}))
    all_parses = set(range(n))
    for shift in range(n):
        rotated = data[shift:] + data[:shift]
        for ends in brute_cuts(rotated, allowed):
            boundaries = {(shift + i) % n for i in ends}
            all_parses.intersection_update(boundaries)
            require(forced <= boundaries, "cyclic certificate crossed by a rotated parse")
    if longest <= n:
        require(forced == all_parses, "padding with literals must make the rule exact")
    else:
        # The production corpus has full marked laps. For an arbitrary multicycle
        # input longer words from another cycle can match across several laps.
        short_words = tuple(w for w in allowed if len(w) <= n)
        require(
            set(cyclic_certificate(data, short_words)) == all_parses,
            "one-lap exactness when an off-cycle dictionary word is longer",
        )
    return tuple(sorted(forced))


def check_sections():
    totals = Counter()
    for sigma, max_n in [(2, 6), (3, 5)]:
        for n in range(1, max_n + 1):
            for column in product(range(sigma), repeat=n):
                last = bytes(column)
                totals["columns"] += 1
                for size in range(1, n + 1):
                    for ranks in combinations(range(n), size):
                        section = set(ranks)
                        edges = return_graph(last, section)
                        dictionary = tuple(sorted({word for word, row in edges.values()}))
                        totals["sections"] += 1
                        for mark in ranks:
                            words = marked_lap(edges, mark)
                            data = b"".join(words)
                            count, _, _ = check_parses(data, dictionary)
                            cyclic_certificate(data, dictionary)
                            totals["marked_laps"] += 1
                            totals["laps_shorter_than_column"] += len(data) < n
                            totals["multiple_parses"] += count > 1
                            # Any positive prefix of this lap ending at a retained row
                            # can also be an anchor-to-anchor segment.
                            prefix = b""
                            for word in words:
                                prefix += word
                                check_parses(prefix, dictionary)
                                totals["segments"] += 1
    return dict(sorted(totals.items()))


def fifo_outputs(records, lanes):
    # Choose writes in producer order, then allow every interleaving of queue
    # heads. This direct semantics does not use a subsequence theorem.
    outputs = set()
    for writes in product(range(lanes), repeat=len(records)):
        queues = [[] for _ in range(lanes)]
        for lane, word in zip(writes, records):
            queues[lane].append(word)

        def pop(prefix, offsets):
            if len(prefix) == sum(map(len, records)):
                outputs.add(prefix)
                return
            for k, i in enumerate(offsets):
                if i < len(queues[k]):
                    new = offsets[:k] + (i + 1,) + offsets[k + 1 :]
                    pop(prefix + queues[k][i], new)

        pop(b"", (0,) * lanes)
    return outputs


def check_fifos():
    words = (b"a", b"aa", b"b", b"ab", b"c")
    cases = 0
    for n in range(1, 5):
        # Enumerate all producer orders that are nondecreasing by terminal byte.
        for records in product(words, repeat=n):
            if any(u[-1] > v[-1] for u, v in zip(records, records[1:])):
                continue
            dictionary = tuple(sorted(set(records)))
            for k in range(1, 3):
                for data in fifo_outputs(records, k):
                    _, _, bound = check_parses(data, dictionary)
                    require(bound <= k, "direct FIFO delivery violates bound")
                    cases += 1
    return cases


def check_witness():
    edges = return_graph(b"100020", {0, 1, 2, 4, 5})
    native = marked_lap(edges, 1)
    alternate = (b"00", b"0", b"2", b"1", b"0")
    rotated = (b"00", b"0", b"0", b"2", b"1")
    require(native == (b"0", b"00", b"2", b"1", b"0"), "native words")
    require(
        Counter(native) == Counter(alternate) == Counter(rotated),
        "all three factorizations use the same token inventory",
    )
    data = b"".join(native)
    require(data == b"000210" == b"".join(alternate), "moving an internal cut")
    require(data[-1:] + data[:-1] == b"".join(rotated), "straddling the marked origin")
    dictionary = tuple(sorted(set(native)))
    finite = check_parses(data, dictionary)
    ring = cyclic_certificate(data, dictionary)
    require(
        finite == (3, (3, 4, 5, 6), 3) and ring == (3, 4, 5),
        "spurious forced terminal at linear endpoint",
    )
    wiring = tuple(
        w for w, target in sorted(edges.values(), key=lambda pair: (pair[0][-1], pair[1]))
    )
    require(wiring == (b"0", b"0", b"00", b"1", b"2"), "native wiring")
    require(
        data not in fifo_outputs(wiring, 2) and data in fifo_outputs(wiring, 3),
        "exact linear FIFO width",
    )
    return finite, ring


if __name__ == "__main__":
    print("witness (linear parses/cuts/width, circular cuts)", check_witness())
    print("BWT sections", check_sections())
    print("direct FIFO output cases", check_fifos())
