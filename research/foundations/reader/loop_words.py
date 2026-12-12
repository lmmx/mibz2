"""Complete the full-word layout calculation with closed-chain constraints."""

import sys, csv
from reader_words import labels, constraint, ways, dp, price, read


def allcovers(parts, steps, a, b):
    # all minimal covers fitting a rectangle, not only optimal partial costs
    def walk(k, x, y, c):
        if k == 0:
            yield c
            return
        for (i, j), more in parts[k - 1]:
            if any(i + p <= x and j + q <= y for p, q in steps[k - 1]):
                yield from walk(k - 1, x - i, y - j, c | more)

    yield from walk(len(parts), a, b, set())


def loops(m, obs, c):
    successors = {
        x: y for s, l in enumerate(obs) for (x, y), w in l.items() if (s, w) not in c
    }
    left = set(successors)
    while left:
        start = min(left)
        x = start
        cycle = []
        while x in left:
            cycle.append(x)
            left.remove(x)
            x = successors[x]
        if x == start:
            yield cycle


def inner(w, alt):
    h = len(w)
    out = [{} for _ in w]
    total = sum(w) // 8 * 8
    for side, route in enumerate((range(h), alt)):
        cur = 0
        for x in route:
            for off in sorted(
                set(range(1, min(25, w[x]))) | set(range(max(1, w[x] - 24), w[x]))
            ):
                z = cur + off
                out[x].setdefault(off, set())
                if z % 8 and z < total:
                    out[x][off].add((side, z // 8))
            cur += w[x]
    return out


def price_and_cut(c, obs, cycles, inside, budget):
    unused = [budget - sum(x[0] == s for x in c) for s in (0, 1)]
    options = []
    for r in cycles:
        menu = {}

        def append(words, site):
            extra = words - c
            a, b = (sum(x[0] == s for x in extra) for s in (0, 1))
            if a <= unused[0] and b <= unused[1]:
                menu.setdefault((a, b), (extra, site))

        for j, x in enumerate(r):
            y = r[(j + 1) % len(r)]
            append({(s, a[x, y]) for s, a in enumerate(obs) if (x, y) in a}, None)
            for off, words in inside[x].items():
                append(words, (x, off))
        if not menu:
            return
        options.append(menu)

    def rec(idx, a, b, cover, cuts):
        if idx == len(options):
            return cover, cuts
        for (i, j), (v, r) in sorted(options[idx].items()):
            if i <= a and j <= b:
                z = rec(idx + 1, a - i, b - j, cover | v, cuts + ([r] if r else []))
                if z is not None:
                    return z

    return rec(0, *unused, c, [])


def impose(w, obs, c, cuts):
    m = len(w)
    last = {i: i for i in range(m)}
    units = [[i, 0, w[i]] for i in range(m)]
    for x, off in cuts:
        assert units[x][2] == w[x]
        units[x][2] = off
        last[x] = len(units)
        units.append((x, off, w[x]))
    prev = {}
    succ = {}
    for s, r in enumerate(obs):
        for (x, y), key in r.items():
            if (s, key) in c:
                continue
            a = last[x]
            assert prev.setdefault(y, a) == a and succ.setdefault(a, y) == y
    ans = []
    for i in range(len(units)):
        if i not in prev:
            j = i
            while True:
                ans.append(units[j])
                if j not in succ:
                    break
                j = succ[j]
    assert len(ans) == len(units)
    return ans


def verify(w, alt, tape):
    starts = {}
    ends = {}
    pieces = [[] for _ in w]
    x = 0
    for v, a, b in tape:
        assert 0 <= a < b <= w[v]
        pieces[v].append((a, b))
        starts[v, a] = x
        x += b - a
        ends[v, b] = x
    for e, l in zip(pieces, w):
        j = 0
        for a, b in sorted(e):
            assert a == j
            j = b
        assert j == l
    total = x // 8 * 8
    out = []
    for route in (range(len(w)), alt):
        k = 0
        prev = 0
        helped = set()
        gaps = 0
        for v in route:
            for a, b in sorted(pieces[v]):
                if k and prev != starts[v, a]:
                    gaps += 1
                    if k < total and k % 8:
                        helped.add(k // 8)
                prev = ends[v, b]
                k += b - a
        out += [len(helped), 1 + gaps]
    return tuple(out)


def solve(w, alt, row):
    obs = [labels(w, v) for v in (range(len(w)), alt)]
    e = constraint(*obs)
    parts = list(ways(e))
    steps = dp(parts)
    lower = min(map(max, steps[-1]))
    inside = inner(w, alt)
    tried = 0
    for budget in range(lower, lower + 5):
        for c in allcovers(parts, steps, budget, budget):
            tried += 1
            cycles = list(loops(len(w), obs, c))
            a = price_and_cut(c, obs, cycles, inside, budget)
            if not a:
                continue
            pay, cuts = a
            tape = impose(w, obs, pay, cuts)
            sa, ra, sb, rb = verify(w, alt, tape)
            assert max(sa, sb) == budget
            return [
                *price(row, obs),
                lower,
                budget,
                tried,
                len(cycles),
                len(cuts),
                sa,
                sb,
                ra,
                rb,
                " ".join(f"{v}/{a}/{b}" for v, a, b in tape),
            ]
    raise ArithmeticError("bound not resolved")


if __name__ == "__main__":
    out = csv.writer(sys.stdout, lineterminator="\n")
    out.writerow(
        "id,rowA,rowB,lower,optimum,tried,cycles,inside,a,b,readsA,readsB,layout".split(
            ","
        )
    )
    for i, *cols in read(sys.argv[1]):
        out.writerow([i, *solve(*cols)])
