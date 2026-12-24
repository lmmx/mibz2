"""Exhaust small permutations, including legacy-edge preservation on a diagnostic stop.

All vertex indices, anchor memberships, words and lengths are synthetic. The
dense graph is used by the reference path walks only. The event loop uses one
(u, v, packed word, length) at a time. Run with python3, no third-party modules.
"""

from itertools import permutations


def instance(successor, mask, order, row_mode):
    n = len(successor)
    anchors = [u for u in range(n) if mask & (1 << u)]
    sink = {a: n + i for i, a in enumerate(anchors)}
    # Any value of the old F is legal in row mode. Poison exposes a stale
    # read even for full/short/tagged words. Identity init is charged otherwise.
    f = [0xFFFFFFFF - i for i in range(n)] if row_mode else list(range(n))
    tail = [0] * n
    weight = [None] * n
    predecessor = [successor.index(v) for v in range(n)]  # trace generation only
    length = [1 + (u * 17 + v * 31) % 270 for u, v in enumerate(successor)]
    packed = [((i + 1) << 8) | v for i, v in enumerate(successor)]
    committed = [False] * n
    # A decoder that needs fallback can finish the original packed image.
    # The model retains the array even after a local closure disables the join.
    local_stop = False
    for v in order:
        u = predecessor[v]
        incoming = sink.get(v, v)
        if not local_stop:
            h = u if row_mode and (u >= v or u in sink) else f[u]
            assert h < n  # catches any stale/committed packed-word read
            if h == incoming:
                local_stop = True
            else:
                right = tail[v] if incoming == v else 0
                t = right - 1 if right else incoming
                w = length[u]
                if h != u:
                    w += weight[h]
                if right:
                    w += weight[v]
                tail[h] = t + 1
                weight[h] = w
                if t < n:
                    assert not committed[t] and t != u
                    f[t] = h
        f[u] = packed[u]
        committed[u] = True

        # Independent prefix oracle. Follow each true exposed start, allowing
        # completed paths, and verify every previously finalized forward cell.
        for start in range(n):
            if committed[start]:
                assert f[start] == packed[start]
            if local_stop or not committed[start]:
                continue
            if start not in sink and committed[predecessor[start]]:
                continue
            end = start
            total = 0
            for _ in range(n):
                total += length[end]
                end = successor[end]
                if end in sink:
                    end = sink[end]
                    break
                if not committed[end]:
                    assert f[end] == start
                    break
            else:
                raise AssertionError("prefix reference failed to reach an exposed end")
            assert tail[start] == end + 1 and weight[start] == total

    assert f == packed
    if local_stop:
        return "unanchored_cycle"

    roots = {a: anchors[tail[a] - 1 - n] for a in anchors}
    root = anchors[0]
    seen = set()
    while root not in seen:
        seen.add(root)
        root = roots[root]
    assert root == anchors[0]
    return "single_lap" if len(seen) == len(roots) else "separate_root_cycles"


def one_cycle(successor):
    pos = 0
    for i in range(1, len(successor) + 1):
        pos = successor[pos]
        if not pos:
            return i == len(successor)
    raise AssertionError("not a permutation")


def compare(n, successor, counts):
    destinations = tuple(range(n))
    expected_single = one_cycle(successor)
    for mask in range(1, 1 << n):
        for order in permutations(destinations):
            verdict = instance(successor, mask, order, False)
            assert (verdict == "single_lap") == expected_single
            counts["arbitrary_" + verdict] += 1
        verdict = instance(successor, mask, destinations, True)
        assert (verdict == "single_lap") == expected_single
        counts["row_" + verdict] += 1


def local_view(successor, buckets, order, pos):
    # Synthetic words, one byte each. Their actual forward-cell payload is
    # (destination, code=bucket[destination]); both read-only observations
    # are compared. Cut vertex zero. Include n, left-path weight, and ordinal.
    n = len(successor)
    pred = [successor.index(v) for v in range(n)]
    done = {pred[v] for v in order[:pos]}
    v = order[pos]
    u = pred[v]
    assert v != 0 and v in done
    h = u
    left = 0
    while h and pred[h] in done:
        h = pred[h]
        left += 1
    far = v
    path = []
    while far in done:
        far = successor[far]
        path.append(far)
        if far == 0:
            break
    assert len(path) >= 2
    word = lambda dest: (buckets[dest] << 8) | dest
    return (n, pos, u, v, word(v), word(successor[v]), h, left), tuple(path)


def witnesses():
    buckets = (1, 0, 0, 1, 0, 0)
    for name, order, pos, a, b in [
        ("row", range(6), 4, (4, 2, 3, 5, 1, 0), (4, 2, 5, 0, 1, 3)),
        (
            "two_bucket",
            sorted(range(6), key=lambda v: (buckets[v], v)),
            3,
            (1, 3, 0, 5, 2, 4),
            (2, 0, 3, 5, 1, 4),
        ),
    ]:
        assert one_cycle(a) and one_cycle(b)
        ka, pa = local_view(a, buckets, order, pos)
        kb, pb = local_view(b, buckets, order, pos)
        assert ka == kb and pa[-1] != pb[-1]
        print(name, "local view", ka, "right paths from v", pa, pb)


def main():
    from collections import Counter

    counts = Counter()
    for n in range(1, 6):
        for successor in permutations(range(n)):
            # Up to four rows include multi-cycle permutations as fallback
            # probes. Five rows exhaust all single cycles only.
            if n < 5 or one_cycle(successor):
                compare(n, successor, counts)
    for name, count in sorted(counts.items()):
        print(name, count)
    witnesses()


if __name__ == "__main__":
    main()
