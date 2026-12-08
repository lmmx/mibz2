"""Monoid-valued excursion values over the departure and arrival filtrations: exact checks.

Claims A-E of ../README.md, checked against direct LF walks on every column over {a,b} up to
length 10 and over {a,b,c} up to length 7 (arbitrary columns, not only BWT images), every base
interval, and on seeded random columns. Python 3 standard library only.

    python3 composition_law.py            # full run (K1 + K2)
    python3 composition_law.py --quick    # smaller exhaustive range, for a smoke test
"""

import functools
import itertools
import random
import sys

# ---------------------------------------------------------------------------------------------
# Columns, LF, runs


def lf_map(col):
    """Stable LF of an arbitrary column (letters compared with <)."""
    starts, total = {}, 0
    for c in sorted(set(col)):
        starts[c] = total
        total += col.count(c)
    seen, lf = {}, []
    for c in col:
        lf.append(starts[c] + seen.get(c, 0))
        seen[c] = seen.get(c, 0) + 1
    return lf


def run_ends(col):
    """For each row, the end of the maximal run of equal letters containing it."""
    ends, start = [0] * len(col), 0
    for i in range(1, len(col) + 1):
        if i == len(col) or col[i] != col[start]:
            for j in range(start, i):
                ends[j] = i
            start = i
    return ends


def runs(col):
    """Number of maximal runs of the column."""
    return sum(1 for i in range(len(col)) if i == 0 or col[i] != col[i - 1])


def image_ends(col, lf):
    """For each row z, the end of the interval LF(R) containing z, R the L-run of Psi(z)."""
    n = len(col)
    ends = run_ends(col)
    out = [0] * n
    start = 0
    while start < n:
        e = ends[start]
        a, b = lf[start], lf[start] + (e - start)
        for z in range(a, b):
            out[z] = b
        start = e
    return out


def split_at_base(start, length, lo, hi):
    """Split the row interval at the base's ends; yield (start, end, inside base)."""
    a, end = start, start + length
    while a < end:
        if lo <= a < hi:
            b = min(hi, end)
        elif a < lo:
            b = min(lo, end)
        else:
            b = end
        yield a, b, lo <= a < hi
        a = b


def join(c, p):
    """Prepend for words: letters may be strings (derived letters) or single characters."""
    return c + p


# ---------------------------------------------------------------------------------------------
# Reference: direct walks


def direct(col, lf, lo, hi):
    """{base row: (text-forward return word as a tuple of letters, return row)}."""
    out = {}
    for b in range(lo, hi):
        word, x = [], b
        while True:
            word.append(col[x])
            x = lf[x]
            if lo <= x < hi:
                break
        out[b] = (tuple(reversed(word)), x)
    return out


def columns_of(ref, lo, hi):
    """Maximal intervals of B on which the return word is constant: [(start, end, word)]."""
    cols, s = [], lo
    for x in range(lo + 1, hi + 1):
        if x == hi or ref[x][0] != ref[s][0]:
            cols.append((s, x, ref[s][0]))
            s = x
    return cols


# ---------------------------------------------------------------------------------------------
# Monoids: the free monoid (tuples) and a non-commutative transformation monoid on {0,1,2,3}.

FREE_UNIT = ()


def free_h(c):
    """The free-monoid generator of letter c."""
    return (c,)


def free_mul(p, q):
    """Concatenation."""
    return p + q


TRANS_UNIT = (0, 1, 2, 3)


def trans_mul(f, g):
    """(f . g)(i) = f(g(i)): apply g first. A word u v maps to h(u) . h(v)."""
    return tuple(f[g[i]] for i in range(4))


def make_trans_h(seed):
    """A seeded map from letters to transformations of {0,1,2,3}."""
    rng = random.Random(seed)
    table = {}

    def h(c):
        if c not in table:
            table[c] = tuple(rng.randrange(4) for _ in range(4))
        return table[c]

    return h


def hat(h, mul, unit, word):
    """The homomorphic image of a text-forward word."""
    v = unit
    for c in word:
        v = mul(v, h(c))
    return v


# ---------------------------------------------------------------------------------------------
# Departure wavefront (LF floors), payload law P <- h(c) . P


def departure(col, lf, lo, hi, monoids, letter_key=None):
    """Return (values, nodes, floors_ordered).

    values: {base row: (tuple of payloads, return row)}; nodes: list of (level, base_first,
    length, history) for every sub-piece; floors_ordered: every floor came out row-sorted from
    the stable distribution.
    """
    ends = run_ends(col)
    unit = tuple(m[2] for m in monoids)
    floor = [(lo, hi - lo, lo, unit, ())]
    out, nodes, ordered = {}, [], True
    level = 0
    while floor:
        buckets = {}
        for start, length, base, pay, hist in floor:
            i = 0
            while i < length:
                x = start + i
                k = min(ends[x], start + length) - x
                c, y = col[x], lf[x]
                pay2 = tuple(m[1](m[0](c), p) for m, p in zip(monoids, pay))
                hist2 = (c,) + hist
                nodes.append((level, base + i, k, hist2, x))
                for a, b, inside in split_at_base(y, k, lo, hi):
                    first = base + i + (a - y)
                    if inside:
                        for j in range(b - a):
                            out[first + j] = (pay2, a + j)
                    else:
                        buckets.setdefault(c, []).append((a, b - a, first, pay2, hist2))
                i += k
        keys = sorted(buckets, key=letter_key) if letter_key else sorted(buckets)
        floor = [p for c in keys for p in buckets[c]]
        for p, q in itertools.pairwise(floor):
            if p[0] + p[1] > q[0]:
                ordered = False
        level += 1
    return out, nodes, ordered


# ---------------------------------------------------------------------------------------------
# Bundled departure wavefront in first-target coordinates (#2845's census form): level 0 is one
# node per letter c of B, the interval J_c of LF targets of B's c-rows; later floors as above.


def departure_bundled(col, lf, lo, hi):
    """Return the first-target form of the departure wavefront.

    The result is ({first target o: (word, return row)}, nodes [(level, o_first, length)],
    groups [(o_first, width, step)], exterior sub-pieces as #2845 counts them).
    """
    ends = run_ends(col)
    first, stop = {}, {}
    for i in range(lo, hi):
        c = col[i]
        first.setdefault(c, lf[i])
        stop[c] = lf[i] + 1
    out, nodes, groups, exterior = {}, [], [], 0
    floor = []
    for c in sorted(first):
        a0, w0 = first[c], stop[c] - first[c]
        nodes.append((0, a0, w0))
        for a, b, inside in split_at_base(a0, w0, lo, hi):
            if inside:
                groups.append((a, b - a, 0))
                for j in range(b - a):
                    out[a + j] = ((c,), a + j)
            else:
                floor.append((a, b - a, a, (c,)))
    level = 1
    while floor:
        buckets = {}
        for start, length, origin, word in floor:
            i = 0
            while i < length:
                x = start + i
                k = min(ends[x], start + length) - x
                c, y = col[x], lf[x]
                exterior += 1
                nodes.append((level, origin + i, k))
                w2 = (c,) + word
                for a, b, inside in split_at_base(y, k, lo, hi):
                    o = origin + i + (a - y)
                    if inside:
                        groups.append((o, b - a, level))
                        for j in range(b - a):
                            out[o + j] = (w2, a + j)
                    else:
                        buckets.setdefault(c, []).append((a, b - a, o, w2))
                i += k
        floor = [p for c in sorted(buckets) for p in buckets[c]]
        level += 1
    return out, nodes, groups, exterior


# ---------------------------------------------------------------------------------------------
# Arrival wavefront (Psi floors), payload law Q <- Q . h(c)


def arrival(col, lf, lo, hi, monoids):
    """Return (values, nodes, merges_needed).

    values: {departure base row: (payloads, return row)}; nodes: (level, arrival_first, length,
    future) per sub-piece, future the text-forward letters read so far; merges_needed: number of
    floors whose bucket-ordered concatenation of images is not row-sorted.
    """
    n = len(col)
    psi = [0] * n
    for x, y in enumerate(lf):
        psi[y] = x
    iends = image_ends(col, lf)
    unit = tuple(m[2] for m in monoids)
    floor = [(lo, hi - lo, lo, unit, ())]
    out, nodes, merges = {}, [], 0
    level = 0
    while floor:
        nxt = []
        # Psi takes bucket c onto the c-rows of L; group images by the letter of the step
        # (the F letter of the source), in the order the floor lists them: the analogue of the
        # departure wavefront's stable distribution.
        by_letter = {}
        for start, length, arr, pay, fut in floor:
            i = 0
            while i < length:
                z = start + i
                k = min(iends[z], start + length) - z
                x = psi[z]
                c = col[x]
                pay2 = tuple(m[1](p, m[0](c)) for m, p in zip(monoids, pay))
                fut2 = fut + (c,)
                nodes.append((level, arr + i, k, fut2, z))
                for a, b, inside in split_at_base(x, k, lo, hi):
                    first = arr + i + (a - x)
                    if inside:
                        for j in range(b - a):
                            out[a + j] = (pay2, first + j)
                    else:
                        by_letter.setdefault(c, []).append((a, b - a, first, pay2, fut2))
                i += k
        nxt = [p for c in sorted(by_letter) for p in by_letter[c]]
        if any(p[0] + p[1] > q[0] for p, q in itertools.pairwise(nxt)):
            merges += 1
        floor = sorted(nxt)  # the merge the Psi direction needs
        level += 1
    return out, nodes, merges


# ---------------------------------------------------------------------------------------------
# Checks for one (column, base)


def omega_key():
    """Sort key for the order uv < vu on words."""
    return functools.cmp_to_key(lambda u, v: -1 if u + v < v + u else (1 if u + v > v + u else 0))


class Tally:
    """Failure counts, first witnesses and aggregate statistics."""

    def __init__(self):
        """Start empty."""
        self.cases = 0
        self.fail = {}
        self.witness = {}
        self.stats = {}

    def bad(self, name, info):
        """Count a failure of check `name` and keep its first witness."""
        self.fail[name] = self.fail.get(name, 0) + 1
        self.witness.setdefault(name, info)

    def add(self, name, v):
        """Add v to statistic `name`."""
        self.stats[name] = self.stats.get(name, 0) + v

    def mx(self, name, v):
        """Keep the maximum of statistic `name`."""
        self.stats[name] = max(self.stats.get(name, v), v)


def check_case(col, lo, hi, tally, trans_h, stages):
    """Check claims A-E on one column and base; `stages` selects sub-bases for D."""
    n = len(col)
    lf = lf_map(col)
    ref = direct(col, lf, lo, hi)
    monoids = [(free_h, lambda c_, p: c_ + p, FREE_UNIT), (trans_h, trans_mul, TRANS_UNIT)]
    info = ("".join(map(str, col)), lo, hi)
    tally.cases += 1

    # A: departure law, values exact in both monoids, history constant on nodes.
    dep, dnodes, ordered = departure(col, lf, lo, hi, monoids)
    for b, (word, ret) in ref.items():
        pay, r = dep[b]
        if pay[0] != word or r != ret or pay[1] != hat(trans_h, trans_mul, TRANS_UNIT, word):
            tally.bad("A values", info)
            break
    if not ordered:
        tally.bad("A floor order", info)
    for level, first, k, hist, _ in dnodes:
        for b in range(first, first + k):
            w = ref[b][0]
            if len(w) <= level or w[len(w) - level - 1 :] != hist:
                tally.bad("A history constant", info)
                break

    # E and the census identification: columns.
    cols = columns_of(ref, lo, hi)
    for s, e, w in cols:
        # constant word implies the return map is a translation on the column (#2858 Thm A form)
        if any(ref[x][1] != ref[s][1] + (x - s) for x in range(s, e)):
            tally.bad("E columns translate", info)
    cuts_bound = (runs(col) - 1) + (lo > 0) + (hi < n) + 1
    if len(cols) > cuts_bound:
        tally.bad("E column bound", info + (len(cols), cuts_bound))
    tally.mx("E max columns - (r+2)", len(cols) - (runs(col) + 2))
    if len(cols) == cuts_bound:
        tally.add("E bound attained", 1)

    # Leaves of the departure tree are the columns.
    cells = sum(len(w) for _, _, w in cols)

    # B: backward over departure. N<-> = sum over nodes of the columns meeting them = |C|.
    col_of = {}
    for idx, (s, e, _) in enumerate(cols):
        for x in range(s, e):
            col_of[x] = idx
    nboth = 0
    excess = 0
    for level, first, k, hist, _ in dnodes:
        m = len({col_of[b] for b in range(first, first + k)})
        # maximal sub-intervals on which the remaining word is constant
        segs = 1 + sum(
            1
            for b in range(first + 1, first + k)
            if ref[b][0][: len(ref[b][0]) - level - 1]
            != ref[b - 1][0][: len(ref[b - 1][0]) - level - 1]
        )
        if segs != m:
            tally.bad("B segments = columns per node", info)
        # remaining word constant iff one column
        const = all(
            ref[b][0][: len(ref[b][0]) - level - 1]
            == ref[first][0][: len(ref[first][0]) - level - 1]
            for b in range(first, first + k)
        )
        if const != (m == 1):
            tally.bad("B constant iff one column", info)
        nboth += segs
        excess += m - 1
    nfwd = len(dnodes)
    if nboth != cells:
        tally.bad("B N<-> = |C|", info + (nboth, cells))
    if cells - nfwd != excess:
        tally.bad("B |C| - N-> identity", info)

    # B in first-target coordinates (#2845): values exact; groups are the maximal first-target
    # intervals with constant word; cells S + groups; |C_b| - N->_b = sum over nodes of (m - 1).
    bout, bnodes, bgroups, bext = departure_bundled(col, lf, lo, hi)
    for b, (word, ret) in ref.items():
        if bout.get(lf[b]) != (word, ret):
            tally.bad("Bb values", info)
            break
    word_at = {o: v[0] for o, v in bout.items()}
    bgroups.sort()
    for (o1, w1, _), (o2, w2, _) in itertools.pairwise(bgroups):
        if o1 + w1 == o2 and word_at[o1] == word_at[o2] and bout[o1][1] + w1 == bout[o2][1]:
            tally.bad("Bb groups maximal", info)
    S = sum(st for _, _, st in bgroups)
    cells_b = S + len(bgroups)
    if cells_b != sum(len(word_at[o]) for o, _, _ in bgroups):
        tally.bad("Bb S + groups = cells", info)
    grp_of = {}
    for idx, (o, w, _) in enumerate(bgroups):
        for j in range(o, o + w):
            grp_of[j] = idx
    excess_b = sum(len({grp_of[o] for o in range(of, of + k)}) - 1 for _, of, k in bnodes)
    if cells_b - len(bnodes) != excess_b:
        tally.bad("Bb |C| - N-> identity", info)
    sigma_b = len({col[i] for i in range(lo, hi)})
    if len(bnodes) != bext + sigma_b:
        tally.bad("Bb nodes = exterior sub-pieces + sigma_B", info)
    if len(bnodes) > nfwd or cells_b > cells:
        tally.bad("Bb bundled no larger", info)
    tally.add("N->_b", len(bnodes))
    tally.add("|C_b|", cells_b)

    # C: arrival wavefront.
    arr, anodes, merges = arrival(col, lf, lo, hi, monoids)
    for b, (word, ret) in ref.items():
        pay, r = arr[b]
        if pay[0] != word or r != ret or pay[1] != hat(trans_h, trans_mul, TRANS_UNIT, word):
            tally.bad("C values", info)
            break
    # future (text-forward prefix) constant on arrival nodes, keyed by arrival row
    inv = {ret: b for b, (_, ret) in ref.items()}
    for level, first, k, fut, _ in anodes:
        for a in range(first, first + k):
            w = ref[inv[a]][0]
            if len(w) <= level or w[: level + 1] != fut:
                tally.bad("C future constant", info)
                break
    nback = len(anodes)
    # Classes in word-algebra #151's sense (Thm 4, read independently): exterior rows grouped
    # by the letters already read. On departure floors these are the exterior parts of node
    # images keyed by history (past classes); on arrival floors, keyed by the text-forward
    # prefix read so far. Past classes must be row intervals; arrival classes need not be.
    psi = [0] * n
    for x_, y_ in enumerate(lf):
        psi[y_] = x_
    for name, nodes_, step in (
        ("A equal-past classes are intervals", dnodes, lf),
        ("C arrival classes", anodes, psi),
    ):
        groups_ = {}
        for level, _, k, key_, x0 in nodes_:
            for a, b, inside in split_at_base(step[x0], k, lo, hi):
                if not inside:
                    groups_.setdefault((level, key_), []).append((a, b - a))
        broken = 0
        for ivs in groups_.values():
            ivs.sort()
            if any(a + w != b for (a, w), (b, _) in itertools.pairwise(ivs)):
                broken += 1
        if name.startswith("A"):
            if broken:
                tally.bad(name, info)
            tally.add("A exterior past classes", len(groups_))
        else:
            tally.add("C exterior arrival classes", len(groups_))
            tally.add("C arrival classes not intervals", broken)
            if broken:
                tally.add("C cases with a non-interval arrival class", 1)
                tally.witness.setdefault("C non-interval arrival class witness", info)
    # dual of B: columns in return-row coordinates are g(J); |C| - N<- = sum over nodes (m' - 1)
    gcol = {}
    for idx, (s0, e0, _) in enumerate(cols):
        for x in range(s0, e0):
            gcol[ref[x][1]] = idx
    if cells - nback != sum(
        len({gcol[a] for a in range(f, f + k)}) - 1 for _, f, k, _, _ in anodes
    ):
        tally.bad("C |C| - N<- identity", info)
    if nback > cells or nfwd > cells:
        tally.bad("C N<=|C|", "C |C| - N<- identity", info)
    if merges:
        tally.add("C cases needing a merge", 1)
        tally.witness.setdefault("C merge witness", info)
    tally.add("N->", nfwd)
    tally.add("N<-", nback)
    tally.add("|C|", cells)
    # tries of distinct return words: suffix trie (departure) and prefix trie (arrival)
    words = {w for _, _, w in cols}
    suf = {w[i:] for w in words for i in range(len(w))}
    pre = {w[: i + 1] for w in words for i in range(len(w))}
    if len(suf) > nfwd or len(pre) > nback:
        tally.bad("C tries are quotients", info)
    tally.add("suffix-trie nodes", len(suf))
    tally.add("prefix-trie nodes", len(pre))
    if nfwd < nback:
        tally.add("cases N-> < N<-", 1)
    elif nfwd > nback:
        tally.add("cases N-> > N<-", 1)

    # D: composition in stages over every (or one random) sub-base.
    if stages:
        m = hi - lo
        dcol = [None] * m
        g = [0] * m
        for b, (w, r) in ref.items():
            dcol[b - lo] = "".join(map(str, w))
            g[b - lo] = r - lo
        # the interval theorem: stable LF of D under uv<vu equals the return map
        key = omega_key()
        if lf_map_keyed(dcol, key) != g:
            tally.bad("D interval theorem", info)
        subs = (
            stages
            if isinstance(stages, list)
            else [(a, b) for a in range(m) for b in range(a + 1, m + 1)]
        )
        free_str = [(lambda c_: c_, join, "")]
        for a, b in subs:
            ref2 = direct(col, lf, lo + a, lo + b)
            dep2, n2, ord2 = departure(dcol, g, a, b, free_str, letter_key=key)
            if not ord2:
                tally.bad("D derived floor order", info + (a, b))
            for x in range(a, b):
                pay, r = dep2[x]
                w, rr = ref2[lo + x]
                if pay[0] != "".join(map(str, w)) or r + lo != rr:
                    tally.bad("D stage values", info + (a, b))
                    break
            tally.add("D sub-bases", 1)
            n_direct = len(departure(col, lf, lo + a, lo + b, free_str)[1])
            tally.add("D N->(L,B')", n_direct)
            tally.add("D N->(D,B')", len(n2))
            tally.add("D N->(L,B)", nfwd)
            if len(n2) + nfwd < n_direct:
                tally.add("D cases staged total < direct", 1)
                tally.witness.setdefault("D staged-cheaper witness", info + (a, b))
            if len(n2) > n_direct:
                tally.add("D cases derived stage > direct", 1)


def lf_map_keyed(col, key):
    """Stable LF with letters ordered by `key`."""
    starts, total = {}, 0
    for c in sorted(set(col), key=key):
        starts[c] = total
        total += col.count(c)
    seen, lf = {}, []
    for c in col:
        lf.append(starts[c] + seen.get(c, 0))
        seen[c] = seen.get(c, 0) + 1
    return lf


def main():
    """Run K1 and K2 and print the tallies."""
    quick = "--quick" in sys.argv
    trans_h = make_trans_h(7)
    tally = Tally()
    spec = [("ab", 10, 8), ("abc", 7, 6)] if not quick else [("ab", 7, 6), ("abc", 5, 4)]
    for alphabet, nmax, stage_max in spec:
        for n in range(1, nmax + 1):
            for letters in itertools.product(alphabet, repeat=n):
                col = list(letters)
                for lo in range(n):
                    for hi in range(lo + 1, n + 1):
                        check_case(col, lo, hi, tally, trans_h, n <= stage_max)
    k1 = tally.cases
    rng = random.Random(1)
    for _ in range(2000 if not quick else 200):
        n = rng.randint(10, 300)
        col = [rng.choice('ab"0{}:,xyz') for _ in range(n)]
        lo = rng.randrange(n)
        hi = rng.randint(lo + 1, n)
        m = hi - lo
        a = rng.randrange(m)
        b = rng.randint(a + 1, m)
        check_case(col, lo, hi, tally, trans_h, [(a, b)])
    print(f"cases K1 {k1} K2 {tally.cases - k1}")
    names = [
        "A values",
        "A floor order",
        "A history constant",
        "A equal-past classes are intervals",
        "E columns translate",
        "E column bound",
        "B segments = columns per node",
        "B constant iff one column",
        "B N<-> = |C|",
        "B |C| - N-> identity",
        "Bb values",
        "Bb groups maximal",
        "Bb S + groups = cells",
        "Bb |C| - N-> identity",
        "Bb nodes = exterior sub-pieces + sigma_B",
        "Bb bundled no larger",
        "C values",
        "C future constant",
        "C N<=|C|",
        "C |C| - N<- identity",
        "C tries are quotients",
        "D interval theorem",
        "D derived floor order",
        "D stage values",
    ]
    for name in names:
        print(
            f"{name}: {tally.fail.get(name, 0)} failures"
            + (f" (first {tally.witness[name]})" if name in tally.witness else "")
        )
    for name in sorted(tally.stats):
        print(f"{name}: {tally.stats[name]}")
    for name in (
        "C merge witness",
        "C non-interval arrival class witness",
        "D staged-cheaper witness",
    ):
        if name in tally.witness:
            print(f"{name}: {tally.witness[name]}")
    return 1 if tally.fail else 0


if __name__ == "__main__":
    sys.exit(main())
