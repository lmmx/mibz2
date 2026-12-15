"""Brute-force check of the closed-partition lemmas, written independently.

The source is research/inverse-floor/uncross.md (9988f73a); only its
statement was used.

For every primitive necklace (binary through length 11, ternary through 8)
and every partition of its BWT ranks into contiguous intervals:
  * closure: every (interval, letter) occurrence set maps by LF into one interval;
  * uniqueness, decided by direct enumeration of every within-interval
    rearrangement of L and testing whether its LF is a single n-cycle
    (no appeal to the two-swap criterion);
then, on every closed case,
  * L1 chain lemma: the LF image of a free equal-letter gap is free;
on every closed unique case,
  * L2 no two free terminal chords strictly cross;
  * L3 free gaps <= exact max-weight noncrossing terminal set (exhaustive)
        <= bisection relaxation (min over four origins);
  * run boundaries free <= exact max-cardinality noncrossing set <= relaxation;
and, per necklace, the two-swap fact itself (double swap of two disjoint
unequal adjacent pairs is a single lap iff their chords strictly cross).
"""

import itertools
import sys
from collections import Counter


def lyndon_words(k, n):
    """Duval/FKM generation of Lyndon words of length exactly n over k letters."""
    out = []
    w = [-1]
    while w:
        w[-1] += 1
        m = len(w)
        if m == n:
            out.append(tuple(w))
        while len(w) < n:
            w.append(w[len(w) - m])
        while w and w[-1] == k - 1:
            w.pop()
    return out


def bwt(word):
    """BWT column L of the word and the rank of the word itself."""
    n = len(word)
    rots = sorted(range(n), key=lambda i: word[i:] + word[:i])
    L = tuple(word[(i - 1) % n] for i in rots)
    return L, rots.index(0)


def lf_of(L):
    """LF mapping by stable counting."""
    cnt = Counter(L)
    C, acc = {}, 0
    for c in sorted(cnt):
        C[c] = acc
        acc += cnt[c]
    seen = Counter()
    lf = []
    for c in L:
        lf.append(C[c] + seen[c])
        seen[c] += 1
    return lf


def single_lap(lf):
    """Whether LF is one n-cycle."""
    n = len(lf)
    r, k = 0, 0
    while True:
        r = lf[r]
        k += 1
        if r == 0:
            return k == n


def crosses(a, b, c, d):
    """Chords {a,b},{c,d} on a circle strictly cross (no shared endpoint)."""
    if len({a, b, c, d}) < 4:
        return False
    a, b = min(a, b), max(a, b)
    return (a < c < b) != (a < d < b)


def multiset_perms(cell):
    """Distinct rearrangements of one interval's letters."""
    return set(itertools.permutations(cell))


def relax(chords, n):
    """Bisection relaxation, chords = list of (x, y, w); returns (mass, count) min over 4 origins."""
    P = 1
    while P < n:
        P <<= 1
    best_m = best_c = None
    for j in range(4):
        o = j * n // 4
        nodes = {}
        for x, y, w in chords:
            x, y = (x - o) % n, (y - o) % n
            if x > y:
                x, y = y, x
            mx, my = x * P // n, y * P // n
            lev = (mx ^ my).bit_length() - 1
            nodes.setdefault((lev, mx >> (lev + 1)), []).append((x, y, w))
        tm = tc = 0
        for items in nodes.values():
            items.sort(key=lambda t: (t[0], -t[1]))
            for which in (0, 1):
                dp = []
                for i, (x, y, w) in enumerate(items):
                    v = (w if which == 0 else 1) + max(
                        [dp[k] for k in range(i) if items[k][1] >= y], default=0
                    )
                    dp.append(v)
                if which == 0:
                    tm += max(dp)
                else:
                    tc += max(dp)
        best_m = tm if best_m is None else min(best_m, tm)
        best_c = tc if best_c is None else min(best_c, tc)
    return best_m, best_c


def exact_noncrossing(chords):
    """Exact max weight and max size of a pairwise noncrossing chord set."""
    m = len(chords)
    conf = [0] * m
    for i in range(m):
        for j in range(m):
            if i != j and crosses(chords[i][0], chords[i][1], chords[j][0], chords[j][1]):
                conf[i] |= 1 << j
    bm = bc = 0

    def rec(i, allowed, w, c):
        nonlocal bm, bc
        if i == m:
            bm, bc = max(bm, w), max(bc, c)
            return
        if allowed >> i & 1:
            rec(i + 1, allowed & ~conf[i], w + chords[i][2], c + 1)
        rec(i + 1, allowed, w, c)

    rec(0, (1 << m) - 1, 0, 0)
    return bm, bc


def main():
    """Run every check and print the totals."""
    tot = Counter()
    for k, nmax in ((2, 11), (3, 8)):
        for n in range(1, nmax + 1):
            for word in lyndon_words(k, n):
                tot["necklaces"] += 1
                L, prim = bwt(word)
                lf = lf_of(L)
                assert single_lap(lf)
                step = [None] * n
                r = prim
                for s in range(n):
                    step[r] = s
                    r = lf[r]
                pos = [(n - s) % n for s in step]
                # chains
                term = {}
                for x in range(n - 1):
                    y, seen = x, 0
                    while L[y] == L[y + 1]:
                        y = lf[y]
                        seen += 1
                        assert seen <= n, "cycle among gaps"
                    term[x] = y
                weight = Counter(term.values())
                terms = [x for x in range(n - 1) if L[x] != L[x + 1]]
                chords = [(pos[x], pos[x + 1], weight[x]) for x in terms]
                ex_m, ex_c = exact_noncrossing(chords)
                rx_m, rx_c = relax(chords, n) if chords else (0, 0)
                maxfree = -1
                assert ex_m <= rx_m and ex_c <= rx_c, (word, ex_m, rx_m)
                # two-swap fact
                for i, x in enumerate(terms):
                    for y in terms[i + 1 :]:
                        if y <= x + 1:
                            continue
                        L2 = list(L)
                        L2[x], L2[x + 1] = L2[x + 1], L2[x]
                        L2[y], L2[y + 1] = L2[y + 1], L2[y]
                        assert single_lap(lf_of(L2)) == crosses(
                            pos[x], pos[x + 1], pos[y], pos[y + 1]
                        ), word
                        tot["two_swap_pairs"] += 1
                for cuts in range(1 << (n - 1)):
                    tot["partitions"] += 1
                    cell = [0] * n
                    for r in range(1, n):
                        cell[r] = cell[r - 1] + (cuts >> (r - 1) & 1)
                    img = {}
                    closed = True
                    for r in range(n):
                        key = (cell[r], L[r])
                        if img.setdefault(key, cell[lf[r]]) != cell[lf[r]]:
                            closed = False
                            break
                    if not closed:
                        continue
                    tot["closed"] += 1
                    free = [x for x in range(n - 1) if cell[x] == cell[x + 1]]
                    fs = set(free)
                    for x in free:  # L1
                        if L[x] == L[x + 1]:
                            assert lf[x] in fs, ("L1", word, cuts)
                    # uniqueness by enumeration
                    bounds = [0] + [r for r in range(1, n) if cell[r] != cell[r - 1]] + [n]
                    cells = [L[bounds[i] : bounds[i + 1]] for i in range(len(bounds) - 1)]
                    laps = 0
                    for arr in itertools.product(*[multiset_perms(c) for c in cells]):
                        L2 = tuple(itertools.chain.from_iterable(arr))
                        if single_lap(lf_of(L2)):
                            laps += 1
                            if laps > 1:
                                break
                    assert laps >= 1
                    if laps != 1:
                        continue
                    tot["unique"] += 1
                    ft = [x for x in terms if x in fs]
                    for i, x in enumerate(ft):  # L2
                        for y in ft[i + 1 :]:
                            assert not crosses(pos[x], pos[x + 1], pos[y], pos[y + 1]), (
                                "L2",
                                word,
                                cuts,
                            )
                    nfree = len(free)
                    assert nfree <= ex_m <= rx_m, ("L3", word, cuts)
                    assert len(ft) <= ex_c <= rx_c, ("L3c", word, cuts)
                    tot["free_sum"] += nfree
                    tot["exact_sum"] += ex_m
                    tot["relax_sum"] += rx_m
                    if nfree == ex_m:
                        tot["exact_tight"] += 1
                    maxfree = max(maxfree, nfree)
                # per necklace: true minimum intervals in the model vs the two bounds
                assert maxfree >= 0  # the all-singleton partition is closed and unique
                tot["min_intervals_true"] += n - maxfree
                tot["min_intervals_exact_bound"] += n - ex_m
                tot["min_intervals_relax_bound"] += n - rx_m
                tot["necklaces_bound_tight"] += maxfree == ex_m
            print(f"k={k} through n={nmax}: {dict(tot)}", file=sys.stderr, flush=True)
    for key in (
        "necklaces",
        "partitions",
        "closed",
        "unique",
        "two_swap_pairs",
        "free_sum",
        "exact_sum",
        "relax_sum",
        "exact_tight",
        "min_intervals_true",
        "min_intervals_exact_bound",
        "min_intervals_relax_bound",
        "necklaces_bound_tight",
    ):
        print(f"{key}\t{tot[key]}")


if __name__ == "__main__":
    main()
