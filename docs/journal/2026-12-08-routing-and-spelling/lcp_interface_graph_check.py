"""Finite oracles for the LCP interface graph on a primitive cyclic BWT.

Run with Python 3. The checker builds the gaps explicitly, and uses a small
hash-consed concatenation/power grammars for the primary text-order sequence
and, separately, a secondary SA-order construction.
This checks the equations independently of any compressed grammar builder.
"""

from heapq import heappop, heappush
from itertools import groupby, product


def exchange(column):
    n = len(column)
    psi = sorted(range(n), key=column.__getitem__)
    lf = [0] * n
    for i, j in enumerate(psi):
        lf[j] = i
    ranks = []
    rank = 0
    while not ranks or rank:
        ranks.append(rank)
        rank = psi[rank]
    if len(ranks) != n:
        raise ValueError("expected a single LF cycle")
    sa = [0] * n
    for pos, rank in enumerate(ranks):
        sa[rank] = pos
    return psi, sa


def gap_data(column, psi):
    n = len(column)
    first = sorted(column)
    terminal = [-1] * n
    steps = [0] * n
    stops = {}
    # The artificial gap 0 always has LCP zero and is never in a query.
    stops[0] = None
    terminal[0] = 0
    for rank in range(1, n):
        if terminal[rank] >= 0:
            continue
        path = []
        j = rank
        while terminal[j] < 0:
            left, right = psi[j - 1], psi[j]
            if first[j - 1] != first[j]:
                stops[j] = None
            elif right != left + 1:
                stops[j] = (left + 1, right + 1)
            else:
                path.append(j)
                j = right
                continue
            terminal[j] = j
            steps[j] = 0
        for u in reversed(path):
            terminal[u] = terminal[j]
            steps[u] = steps[j] + 1
            j = u
    return terminal, steps, stops


def distances(reverse_graph, sink):
    d = [None] * len(reverse_graph)
    todo = [(0, sink)]
    d[sink] = 0
    while todo:
        value, u = heappop(todo)
        if value != d[u]:
            continue
        for v, weight in reverse_graph[u]:
            alt = value + weight
            if d[v] is None or alt < d[v]:
                d[v] = alt
                heappush(todo, (alt, v))
    return d


def symbolic_solution(sa, terminal, steps, stops):
    n = len(sa)
    graph = []

    def new():
        graph.append([])
        return len(graph) - 1

    def edge(u, v, weight):
        assert weight >= 0
        graph[v].append((u, weight))

    y = {f: new() for f in stops}
    sink = new()
    for f, span in stops.items():
        if span is None:
            edge(y[f], sink, 0)
    # The final rank uses an ordinary signed translation back to the start.
    delta = [q - p for p, q in zip(sa, sa[1:] + sa[:1])]
    cache = {}

    def leaf(rank):
        p, f = sa[rank], terminal[rank]
        return y[f], steps[rank] + p, delta[rank]

    def binary(a, b):
        key = ("cat", a, b)
        if key not in cache:
            u, ka, da = a
            v, kb, db = b
            k = min(ka, kb - da)
            root = new()
            edge(root, u, ka - k)
            edge(root, v, kb - da - k)
            cache[key] = (root, k, da + db)
        return cache[key]

    def power(a, times):
        u, k, d = a
        return u, k - max(0, (times - 1) * d), times * d

    cuts = sorted({0, n} | {x for span in stops.values() if span for x in span})
    elementary = {}
    for left, right in zip(cuts, cuts[1:]):
        elems = []
        for key, group in groupby(map(leaf, range(left, right))):
            elems.append(power(key, sum(1 for _ in group)))
        while len(elems) > 1:
            elems = [
                binary(elems[i], elems[i + 1]) if i + 1 < len(elems) else elems[i]
                for i in range(0, len(elems), 2)
            ]
        root, k, _ = elems[0]
        elementary[left] = (right, root, k - sa[left])
    for f, span in stops.items():
        if span:
            j, end = span
            while j < end:
                j, root, weight = elementary[j]
                edge(y[f], root, 1 + weight)
            assert j == end
    d = distances(graph, sink)
    return [d[y[f]] + h for f, h in zip(terminal, steps)]


def transposed_solution(sa, terminal, steps, stops):
    """Seed text charts, relax grammar edges toward the last terminal occurrence."""
    n = len(sa)
    isa = [0] * n
    for rank, p in enumerate(sa):
        isa[p] = rank
    cuts = sorted({0, n} | {x for span in stops.values() if span for x in span})
    band = [0] * n
    for left, right in zip(cuts, cuts[1:]):
        for rank in range(left, right):
            band[rank] = left

    graph = []

    def new():
        graph.append([])
        return len(graph) - 1

    def arc(u, v, weight):
        assert weight >= 0
        graph[u].append((v, weight))

    y = {f: new() for f in stops}
    sinks = {left: new() for left in cuts[:-1]}
    origin = new()
    for f, span in stops.items():
        if span is None:
            arc(origin, y[f], 0)
        else:
            for left, right in zip(cuts, cuts[1:]):
                if span[0] <= left and right <= span[1]:
                    arc(sinks[left], y[f], 1)
    cache = {}

    def binary(a, b):
        key = a, b
        if key not in cache:
            u = new()
            arc(u, a[0], b[1])
            arc(u, b[0], 0)
            cache[key] = u, a[1] + b[1]
        return cache[key]

    def power(a, times):
        if times == 1:
            return a
        key = "pow", a, times
        if key not in cache:
            u = new()
            arc(u, a[0], 0)
            cache[key] = u, a[1] * times
        return cache[key]

    def chart(p):
        rank = isa[p]
        return terminal[rank], p + steps[rank]

    for (f, end), group in groupby(range(n), chart):
        positions = list(group)
        pieces = []
        for left, g in groupby((band[isa[p]] for p in positions)):
            pieces.append(power((sinks[left], 1), sum(1 for _ in g)))
        while len(pieces) > 1:
            pieces = [
                binary(pieces[i], pieces[i + 1]) if i + 1 < len(pieces) else pieces[i]
                for i in range(0, len(pieces), 2)
            ]
        arc(y[f], pieces[0][0], end - positions[-1])
    d = distances(graph, origin)
    return [d[y[f]] + h for f, h in zip(terminal, steps)]


def brute_check(word):
    n = len(word)
    rotations = [word[i:] + word[:i] for i in range(n)]
    if len(set(rotations)) < n:
        return False
    order = sorted(range(n), key=rotations.__getitem__)
    column = [word[i - 1] for i in order]
    psi, sa = exchange(column)
    terminal, steps, stops = gap_data(column, psi)
    direct = [0]
    for a, b in zip(order, order[1:]):
        direct.append(next(j for j in range(n) if rotations[a][j] != rotations[b][j]))
    assert symbolic_solution(sa, terminal, steps, stops) == direct
    assert transposed_solution(sa, terminal, steps, stops) == direct
    return True


def family(a):
    k = 3**a + 1
    m = 2 * 3 ** (a - 1)
    column = ([1] * m + [2] * m) * (k // 2)
    column[-1] = 0
    psi, sa = exchange(column)
    terminal, _, stops = gap_data(column, psi)
    pairs = sum(len(set(terminal[span[0] : span[1]])) for span in stops.values() if span)
    assert len(list(groupby(column))) == k + 1
    assert pairs >= m * (m - 2)
    return len(column), k + 1, pairs


if __name__ == "__main__":
    cases = sum(
        brute_check(word)
        for sigma, largest in ((2, 10), (3, 7))
        for n in range(1, largest + 1)
        for word in product(range(sigma), repeat=n)
    )
    print(cases, "primitive words, both symbolic constructions equal direct LCP")
    for a in range(2, 7):
        n, r, pairs = family(a)
        print(f"n={n}, r={r}, distinct nonterminal incidences={pairs}")
