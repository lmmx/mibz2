"""Finite checks, complements to the proofs. Run with Python 3.10+ and NumPy."""
from itertools import product
from pathlib import Path
import sys
from evidence import c, decorate

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "2026-12-29-storage-effects"))
import quantale_check as q
import residual_search as old

# A payload combines an old-link transformer with one additive counter.
# Several counters use the same operation coordinatewise.
U = (q.I, 0)
EMPTY = (0, 0, U, ())


def times(a, b):
    return q.then(a[0], b[0]), a[1]+b[1]


def atom(w, pre=U, post=U):
    return 1, w-16, times(pre, post), ((w-16, 1, pre),) if w > 16 else ()


def mul(a, b):
    n, d, t, r = a
    m, e, v, z = b
    high = r[-1][0] if r else 0
    return (n+m, d+e, times(t, v),
            r+tuple((h+d, j+n, times(t, p)) for h, j, p in z if h+d > high))


def query(a, s):
    assert s >= 0
    for h, j, p in a[3]:
        if h > s:
            return j, p
    return None, a[2]


def forget(a):
    n, d, _, r = a
    return n, d, tuple((h, j) for h, j, _ in r)


def direct(words, room):
    d, p = 0, U
    for j, (w, before, after) in enumerate(words, 1):
        p = times(p, before)
        d += w-16
        if w > 16 and d > room:
            return j, p
        p = times(p, after)
    return None, p


def fold(ws):
    a = EMPTY
    for w in ws:
        a = mul(a, atom(*w))
    return a


def exhaustive():
    alphabet = ((15, U, (q.K, 1)), (16, (q.R, 0), U), (17, U, (q.K, 3)),
                (18, (q.R, 2), U), (15, U, U), (17, U, U))
    checks = 0
    for n in range(6):
        for ws in product(alphabet, repeat=n):
            a = fold(ws)
            ends = [0]
            for w, _, _ in ws:
                ends.append(ends[-1]+w)
            assert forget(a) == c.profile(ends, 0, n)
            for cut in range(n+1):
                assert a == mul(fold(ws[:cut]), fold(ws[cut:]))
            for s in range(2*n+2):
                assert query(a, s) == direct(ws, s)
                checks += 1
    print("decorated queries against direct prefixes", checks)


def envelope(a, b):
    if a[:2] != b[:2]:
        return None
    n, d, r = a
    z = []
    for j in range(1, n+1):
        h = max([0]+[v for v, i in r+b[2] if i == j])
        if h > (z[-1][0] if z else 0):
            z.append((h, j))
    return n, d, tuple(z)


def eqonly(a, b):
    return a if a == b else None


def laws():
    unit = forget(EMPTY)

    def page(*ws):
        return forget(fold([(w, U, U) for w in ws]))

    def prod(a, b):
        return None if a is None or b is None else c.compose(a, b)

    def lub(a, b):
        return None if a is None or b is None else envelope(a, b)

    # Same grade. Images of pointwise-max paths are in this finite slice.
    pages = {page(*ws) for n in range(4) for ws in product((15, 16, 17), repeat=n)}
    for a, b in product(pages, repeat=2):
        assert prod(unit, a) == prod(a, unit) == lub(a, a) == a
        assert lub(a, b) == lub(b, a)
        if lub(a, b) is not None:
            assert lub(a, b) in pages
            for room in range(5):
                def when(p):
                    return c.first(room, p[2]) or 999
                assert when(lub(a, b)) == min(when(a), when(b))
        for d in pages:
            assert prod(prod(a, b), d) == prod(a, prod(b, d))
            assert lub(lub(a, b), d) == lub(a, lub(b, d))
            assert prod(a, lub(b, d)) == lub(prod(a, b), prod(a, d))
            assert prod(lub(a, b), d) == lub(prod(a, d), prod(b, d))
    # Partial equality join loses reflected definedness under a masking prefix.
    a, b, p = page(17, 15), page(16, 16), page(15)
    assert a != b and prod(p, eqonly(a, b)) is None
    assert eqonly(prod(p, a), prod(p, b)) is not None
    print("envelope law triples including undefinedness", len(pages)**3)
    print("equality join fails under prefix [15]", prod(p, a))
    # Finite nonempty sets with all pairs of the monoid product.
    def seq(x, y):
        return frozenset(mul(i, j) for i, j in product(x, y))
    small = [EMPTY, atom(15), atom(17, (q.R, 1)), atom(16, (q.K, 2))]
    sets = [frozenset(x for i, x in enumerate(small) if mask & (1 << i))
            for mask in range(1, 16)]
    for x, y, z in product(sets, repeat=3):
        assert seq(x, {EMPTY}) == seq({EMPTY}, x) == x
        assert seq(x, y | z) == seq(x, y) | seq(x, z)
        assert seq(x | y, z) == seq(x, z) | seq(y, z)
        assert seq(seq(x, y), z) == seq(x, seq(y, z))
    print("finite-set law triples", len(sets)**3)


def witnesses():
    k = (q.K, 0)
    a, b = atom(17, k, U), atom(17, U, k)
    assert forget(a) == forget(b) and a[2] == b[2]
    assert [q.then(query(x, 0)[1][0], q.R)[q.L] for x in (a, b)] == [q.X, q.L]
    # Correlated outcomes. A right continuation reads only on the short exit.
    safe = {("done", q.K), ("short", q.I)}
    bad = {("done", q.I), ("short", q.K)}
    def observe(paths):
        return q.worst([q.then(f, q.R if tag == "short" else q.I) for tag, f in paths])
    assert q.worst([f for _, f in safe]) == q.worst([f for _, f in bad])
    assert observe(safe)[q.L] != q.X and observe(bad)[q.L] == q.X
    # Keeping earliest exit plus max work at room zero, routing only passes onward.
    hit, passed, tail = (True, 0), (False, 0), (False, 1)
    def join(a, b):
        return a[0] or b[0], max(a[1], b[1])
    def run(a, b):
        return a if a[0] else (b[0], a[1]+b[1])
    assert run(join(hit, passed), tail) == (True, 0)
    assert join(run(hit, tail), run(passed, tail)) == (True, 1)
    # A pass and a hit are realizable at the same grade.
    for ws, want in [((17, 15), True), ((16, 16), False)]:
        assert (query(fold([(w, U, U) for w in ws]), 0)[0] is not None) == want
    print("separated hit effect, exit correlation and routed maximum work")
    # Equal grade and records, even identical total long work.
    samples = []
    for ws in [(7, 13, 48, 1, 21, 3), (1, 19, 48, 1, 15, 9)]:
        ends = [0]
        for w in ws:
            ends.append(ends[-1]+w)
        full, r = decorate(ends, 0, 6)
        samples.append((c.profile(ends, 0, 6), full, r[0][2]))
    assert samples[0][:2] == samples[1][:2] and samples[0][2] != samples[1][2]
    print("equal geometry and totals, distinct LONG prefixes", samples)
    old.four()
    old.controls()


def ledger_check():
    # Independent reading of committed tables. No corpus reconstruction here.
    fp = {int(r["block"]): int(r["loads"])-int(r["stores"])
          for r in c.source.read("distillate/results/footprint-233.tsv") if r["stage"] == "long"}
    costs = {int(r["block"]): r for r in c.source.read("cost-map/results/block-costs.tsv")
             if r["is_open"] == "1"}
    rows = {int(r["block"]): r for r in c.read_table(c.PREV/"blocks.tsv")}
    assert rows.keys() == fp.keys() == costs.keys() and len(rows) == 233
    gaps = {b: fp[b]-int(costs[b]["long_spells"]) for b in rows}
    assert min(gaps.values()) == 0
    print("LONG visits, probed, affected blocks", sum(fp.values()),
          sum(fp.values())-sum(gaps.values()), sum(v != 0 for v in gaps.values()))
    for b, row in rows.items():
        plain, settled = int(row["plain"]), int(row["settled"])
        assert plain == int(costs[b]["evac_codes"])
        if plain == settled:
            continue
        # Synthetic unequal bytes expose exactly the unrestored positions.
        changed = 2*settled
        original = bytes([1])*(4*int(costs[b]["m"]))
        assert changed <= len(original) and 2*plain <= len(original)
        for saved in (2*plain, changed):
            links = bytearray(original)
            backup = links[:saved]
            links[:changed] = bytes(changed)
            links[:saved] = backup
            assert links.count(0) == max(0, changed-saved)
            assert (links == original) == (saved >= changed)
        print("backup slack", b, 2*plain-changed)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Keep assertions enabled")
    q.laws()
    q.contexts()
    exhaustive()
    laws()
    witnesses()
    ledger_check()
