"""Crossing intervention: sum count-byte length deltas over downward paths."""
from itertools import product


def length_delta(hist, streams, primary):
    """No iteration over the candidate starts. Streams list occupied bytes only."""
    cuts = [0]
    for _, count in hist:
        cuts.append(cuts[-1] + count)
    n = cuts[-1]
    total = 0
    for a, queue in enumerate(streams):
        low, high = cuts[a:a + 2]
        chains = {b: [b] for b in [*cuts, primary, primary + 1]}
        negative_end = high

        def advance(position, consumed):
            for values in chains.values():
                while len(values) < 5 and values[-1] <= position:
                    values.append(max(values[-1], low + consumed))

        for i, dest in enumerate(queue):
            advance(dest, i)
            if low + i <= dest:
                negative_end = min(negative_end, low + i)
        advance(n, high - low)
        start = max(low, chains[low][3])
        stop = negative_end
        cut_out = set()
        for j in range(1, 5):
            l = max(start, chains[primary][j])
            h = min(stop, chains[primary + 1][j])
            if l < h:
                assert h == l + 1
                cut_out.add(l)
        for b, (byte, _) in enumerate(hist):
            l = max(start, chains[cuts[b]][4])
            h = min(stop, chains[cuts[b + 1]][4])
            if l < h:
                count = h - l - sum(l <= x < h for x in cut_out)
                total += count * (byte - 1)
    return total


def verify(last, marks):
    p = sorted(range(len(last)), key=last.__getitem__)
    first = sorted(last)
    n = len(last)
    x, steps = p[0], 1
    while x:
        x = p[x]
        steps += 1
    if steps != n:
        return 0
    alphabet = sorted(set(last))
    queues = [[i for i, z in enumerate(last) if z == a] for a in alphabet]
    hist = list(zip(alphabet, map(len, queues)))
    down = []
    for x in range(n):
        path = [x]
        for _ in range(4):
            path.append(p[path[-1]])
        if path[1] < x and all(first[z] == first[x] for z in path[1:4]):
            down.append(path)
    for mark in marks:
        got = length_delta(hist, list(map(iter, queues)), mark)
        expected = sum(first[path[4]] - 1 for path in down if mark not in path[1:])
        assert got == expected
    return len(marks)


if __name__ == '__main__':
    checks = 0
    for alphabet, end in [([0, 255], 11), ([0, 17, 255], 8)]:
        for n in range(5, end + 1):
            for last in product(alphabet, repeat=n):
                if len(set(last)) == len(alphabet):
                    checks += verify(last, range(n))
    print('all primitive marked columns tested:', checks)
    # Every quartet is strictly descending and none competes. The sole 17
    # distinguishes one token and ensures the cyclic input is primitive.
    for k in (8, 64, 256):
        data = bytes([255] * 4 + [0]) * (k - 1) + bytes([255] * 4 + [17])
        order = sorted(range(len(data)), key=lambda x: data[x:] + data[:x])
        last = bytes(data[x - 1] for x in order)
        mark = order.index(0)
        hist = [(a, last.count(a)) for a in sorted(set(last))]
        def queue(byte):
            return (x for x, a in enumerate(last) if a == byte)
        delta = length_delta(hist, [queue(a) for a, _ in hist], mark)
        assert verify(last, [mark]) and delta == 17 - k
        print('disjoint tokens', k, 'input', len(data), 'delta', delta, 'output', len(data) + delta)
