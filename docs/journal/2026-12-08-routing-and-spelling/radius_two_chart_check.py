"""Check radius-two threshold copies on primitive cyclic BWTs.

Build Phi charts from labelled run ends and primary seams. Pull the charts
back once in image order, overlay both directions, and run a text-order scan.
The explicit rotation array and LCPs supply independent reference answers.
"""

from itertools import product


def cyclic_lcp(a, b):
    return next((j for j, (x, y) in enumerate(zip(a, b)) if x != y), len(a))


def base_charts(sa, bwt, adjacent, direction):
    n = len(sa)
    cuts = {0, n}
    edge = 0 if direction == -1 else n - 1
    for x, p in enumerate(sa):
        y = x + direction
        if x == edge:
            cuts.update((p, p + 1))
        elif bwt[x] != bwt[y] or sa[y] == 0:
            cuts.add(p)
    cuts = sorted(cuts)
    isa = [0] * n
    for x, p in enumerate(sa):
        isa[p] = x
    charts = []
    for start, end in zip(cuts, cuts[1:]):
        x = isa[start]
        y = x + direction
        chart = () if x == edge else ((sa[y] - start, start + adjacent[max(x, y)]),)
        charts.append((start, end, chart))
    return charts


def pull_back(base):
    # Images are disjoint. Splitting in image order and emitting in original
    # chart order avoids sorting the subdivisions of any one chart.
    parts = [[] for _ in base]
    images = []
    for i, (a, b, first) in enumerate(base):
        if first:
            delta, intercept = first[0]
            images.append((a + delta, b + delta, i, delta, intercept))
        else:
            parts[i].append((a, b, ()))
    j = 0
    for u, v, i, delta, intercept in sorted(images):
        while base[j][1] <= u:
            j += 1
        while u < v:
            _, end, second = base[j]
            stop = min(v, end)
            pairs = ((delta, intercept),)
            if second:
                e, h = second[0]
                pairs += ((delta + e, min(intercept, h - delta)),)
            parts[i].append((u - delta, stop - delta, pairs))
            u = stop
            if stop == end and j + 1 < len(base):
                j += 1
    return [piece for group in parts for piece in group]


def overlay(left, right):
    out = []
    i = j = start = 0
    while i < len(left):
        stop = min(left[i][1], right[j][1])
        out.append((start, stop, left[i][2] + right[j][2]))
        if stop == left[i][1]:
            i += 1
        if stop == right[j][1]:
            j += 1
        start = stop
    return out


def limit(p, n, pairs, ordinary):
    return max(
        (min(n - p, h - p, -delta if ordinary else n) for delta, h in pairs if delta < 0), default=0
    )


def scan(charts, n, threshold, ordinary):
    i = p = 0
    copies = []
    while p < n:
        while charts[i][1] <= p:
            i += 1
        _, end, pairs = charts[i]
        size = limit(p, n, pairs, ordinary)
        if size < threshold:
            p = end
        else:
            copies.append((p, size))
            p += size
    return copies


def reference(limits, threshold):
    p = 0
    copies = []
    while p < len(limits):
        width = limits[p]
        if width >= threshold:
            copies.append((p, width))
            p += width
        else:
            p += 1
    return copies


def check(t):
    n = len(t)
    rotations = [t[p:] + t[:p] for p in range(n)]
    if len(set(rotations)) != n:
        return (0, 0, 0)
    sa = sorted(range(n), key=rotations.__getitem__)
    bwt = [t[p - 1] for p in sa]
    adjacent = [0] + [cyclic_lcp(rotations[p], rotations[q]) for p, q in zip(sa, sa[1:])]
    charts = []
    for sign in (-1, 1):
        base = base_charts(sa, bwt, adjacent, sign)
        pieces = pull_back(base)
        assert len(pieces) <= 2 * len(base) - 1
        charts.append(pieces)
    both = overlay(*charts)
    greedy_cases = 0
    for ordinary in (False, True):
        truth = [0] * n
        for x, p in enumerate(sa):
            for q in sa[max(0, x - 2) : x + 3]:
                if q < p:
                    h = cyclic_lcp(rotations[p], rotations[q])
                    truth[p] = max(truth[p], min(h, n - p, p - q if ordinary else n))
        got = [limit(p, n, pairs, ordinary) for a, b, pairs in both for p in range(a, b)]
        assert got == truth, (t, ordinary, got, truth)
        for threshold in range(1, min(n, 8) + 1):
            assert scan(both, n, threshold, ordinary) == reference(truth, threshold)
            greedy_cases += 1
    return (1, 2 * n, greedy_cases)


if __name__ == "__main__":
    counts = [0, 0, 0]
    for alphabet, max_length in ((2, 10), (3, 7)):
        for n in range(1, max_length + 1):
            for t in product(range(alphabet), repeat=n):
                for i, count in enumerate(check(t)):
                    counts[i] += count
    print(
        f"{counts[0]:,} primitive words, {counts[1]:,} pointwise legal extents, "
        f"{counts[2]:,} greedy plans; all agree"
    )
