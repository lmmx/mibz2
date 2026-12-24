"""Exhaustive checks: derived BWTs beyond a single primitive cycle. Python 3.9+.

Companion to extended-bwt-derivation.md (journal, 6 December 2026). It checks, on every
input in the stated finite families:

  1. the derived-BWT theorem for the extended BWT of a multiset of primitive necklaces
     (copies allowed), including primitivity and distinctness of the derived necklaces;
  2. the composition law D_v(D_w(M)) = D_u(M), u = eta_w(v) w, on the same family;
  3. the return-boundary theorem (separating gaps, links H(P), canonical codes
     L_W(j) = F_W(rho_W(j)), vocabulary sizes, recovery of the links from the columns);
  4. non-primitive blocks x^q: the BWT column is the eBWT column of q copies of x, the
     standard permutation has q cycles each spelling x, D_w(x^q) = D_w(x)^q, and the
     text's own rotation shift differs from the standard permutation only inside classes
     of equal rows;
  5. the bzip2 primary-index convention: decoding from any row equal to rotation 0, the
     derived primary pair (row, offset), and reconstruction of the block from the derived
     column, its spelling and that pair;
  6. against libbz2 (Python's bz2 module): the stored origPtr lies in the class of rows
     equal to rotation 0, for every block in the stated family;
  7. that adding the primary row to a context section (instead of carrying the primary
     as a pair) does not in general give an LF: counts, and the smallest counterexample.

Conventions. A collection M is a list of primitive words; copies of a word may repeat.
Rows are pairs (i, p): the rotation of M[i] starting at p, compared by its infinite
periodic continuation (omega order), ties between equal infinite words broken by i.
LF sends (i, p) to (i, p - 1). A context w selects the rows whose infinite word begins
with w. Every assertion failure is a counterexample; the script prints counts only.
"""

import bz2
import sys
from collections import Counter
from itertools import product
from math import gcd


# ----------------------------------------------------------------- words and orders


def primitive(s):
    n = len(s)
    return (
        n > 0 and (s + s).find(s, 1) == n
        if isinstance(s, str)
        else (n > 0 and not any(n % p == 0 and s == s[:p] * (n // p) for p in range(1, n)))
    )


def root(s):
    n = len(s)
    for p in range(1, n + 1):
        if n % p == 0 and s == s[:p] * (n // p):
            return s[:p], n // p


def conjugate(a, b):
    return len(a) == len(b) and any(a == b[i:] + b[:i] for i in range(len(b)))


def omega(word, p, length):
    n = len(word)
    return tuple(word[(p + t) % n] for t in range(length))


def lyndon_words(alphabet, max_len):
    """Duval's generation of all Lyndon words over the ordered alphabet up to max_len."""
    k = len(alphabet)
    w = [-1]
    out = []
    while w:
        w[-1] += 1
        out.append(tuple(alphabet[c] for c in w))
        m = len(w)
        while len(w) < max_len:
            w.append(w[len(w) - m])
        while w and w[-1] == k - 1:
            w.pop()
    return out


class EBWT:
    """Extended BWT of a list of primitive words (tuples), with copy-index ties."""

    def __init__(self, words):
        self.words = words
        self.depth = 2 * max(map(len, words)) + 2  # > a + b - gcd for any two periods
        rows = [(i, p) for i, w in enumerate(words) for p in range(len(w))]
        rows.sort(key=lambda r: (omega(words[r[0]], r[1], self.depth), r[0]))
        self.rows = rows
        self.rank = {r: k for k, r in enumerate(rows)}
        self.L = [words[i][(p - 1) % len(words[i])] for i, p in rows]
        self.F = [words[i][p] for i, p in rows]

    def prefix(self, k, length):
        i, p = self.rows[k]
        return omega(self.words[i], p, length)

    def lf(self, k):
        i, p = self.rows[k]
        return self.rank[(i, (p - 1) % len(self.words[i]))]

    def section(self, w):
        ks = [k for k in range(len(self.rows)) if self.prefix(k, len(w)) == w]
        return ks

    def lcp(self, k):
        """Common prefix of rows k and k+1 as a tuple, or None if the infinite words agree."""
        a, b = self.prefix(k, self.depth), self.prefix(k + 1, self.depth)
        t = 0
        while t < self.depth and a[t] == b[t]:
            t += 1
        return None if t == self.depth else a[:t]


def standard_permutation(L):
    """LF as the stable standard permutation of a column."""
    C = {}
    total = 0
    for c in sorted(set(L)):
        C[c] = total
        total += L.count(c)
    seen = Counter()
    out = []
    for c in L:
        out.append(C[c] + seen[c])
        seen[c] += 1
    return out


def cycles(perm):
    seen = [False] * len(perm)
    out = []
    for s in range(len(perm)):
        if not seen[s]:
            cyc = []
            k = s
            while not seen[k]:
                seen[k] = True
                cyc.append(k)
                k = perm[k]
            out.append(cyc)
    return out


# ----------------------------------------------------------------- derivation


def derive(M, w):
    """Derived collection D_w(M): one derived word per cycle that contains w.

    Returns (derived words as tuples of letter indices, eta: index -> spelled tuple,
    occurrence lists per original cycle, list of original cycle indices kept)."""
    occ = []
    for word in M:
        n = len(word)
        occ.append([p for p in range(n) if omega(word, p, len(w)) == w])
    returns = {}
    for i, word in enumerate(M):
        o = occ[i]
        n = len(word)
        for j, p in enumerate(o):
            length = (o[(j + 1) % len(o)] - p) % n or n
            returns[(i, j)] = omega(word, p, length)
    complete = {r + w for r in returns.values()}
    for a in complete:  # complete return words form a prefix code
        for b in complete:
            assert a == b or b[: len(a)] != a, ("prefix code", M, w)
    letters = sorted(set(returns.values()), key=lambda r: r + w)
    index = {r: t for t, r in enumerate(letters)}
    kept = [i for i in range(len(M)) if occ[i]]
    D = [tuple(index[returns[(i, j)]] for j in range(len(occ[i]))) for i in kept]
    return D, dict(enumerate(letters)), occ, kept


def induced(E, ks):
    """First return of LF to the rows ks: rank -> (destination rank, emitted tuple)."""
    S = set(ks)
    out = {}
    for k in ks:
        i, p = E.rows[k]
        word = E.words[i]
        n = len(word)
        q = p
        emitted = []
        while True:
            q = (q - 1) % n
            emitted.append(word[q])
            if E.rank[(i, q)] in S:
                break
        out[k] = (E.rank[(i, q)], tuple(reversed(emitted)))
    return out


def contexts_of(M, max_len):
    out = set()
    for word in M:
        for p in range(len(word)):
            for length in range(1, max_len + 1):
                out.add(omega(word, p, length))
    return sorted(out, key=lambda c: (len(c), c))


# ----------------------------------------------------------------- checks 1-3


def check_collection(M, stats, ctx_extra=2, comp_len=3):
    E = EBWT(M)
    n = len(E.rows)
    # eBWT LF is the standard permutation of its column; its cycles are the words.
    sp = standard_permutation(E.L)
    assert sp == [E.lf(k) for k in range(n)], ("eBWT standard permutation", M)
    stats["collections"] += 1
    gaps = [E.lcp(k) for k in range(n - 1)]
    links = {k: None if P is None else repeat_link(P) for k, P in enumerate(gaps)}
    check_link_vertices(gaps, links, M)
    maxlen = max(map(len, M))
    for w in contexts_of(M, maxlen + ctx_extra):
        ks = E.section(w)
        assert ks == list(range(ks[0], ks[0] + len(ks))), ("contiguous", M, w)
        D, eta, occ, kept = derive(M, w)
        # Lemma 1, extended: derived words primitive; conjugate iff the originals are.
        for a in range(len(D)):
            assert primitive(D[a]), ("derived primitive", M, w)
            for b in range(a + 1, len(D)):
                assert conjugate(D[a], D[b]) == conjugate(M[kept[a]], M[kept[b]]), (
                    "distinct",
                    M,
                    w,
                )
        ED = EBWT(D)
        # Theorem 1: w-rows in order are the derived rows; first return is derived LF.
        to_orig = {
            ED.rank[(a, j)]: E.rank[(kept[a], occ[kept[a]][j])]
            for a in range(len(D))
            for j in range(len(D[a]))
        }
        assert [to_orig[d] for d in range(len(ED.rows))] == ks, ("row order", M, w)
        first = induced(E, ks)
        for d in range(len(ED.rows)):
            dest, emitted = first[to_orig[d]]
            assert dest == to_orig[ED.lf(d)], ("destination", M, w)
            assert emitted == eta[ED.L[d]], ("emitted word", M, w)
        stats["contexts"] += 1
        stats["multi_cycle_contexts"] += len(D) > 1
        stats["dropped_cycles"] += len(D) < len(M)
        # Theorem 3: return boundaries.
        check_boundaries(E, ks, w, D, ED, to_orig, gaps, links, eta, stats)
        # Theorem 2: composition, every derived context of length <= comp_len.
        for v in contexts_of(D, comp_len):
            u = sum((eta[c] for c in v), ()) + w
            Dv = ED.section(v)
            lifted = {
                to_orig[k]: (to_orig[d], sum((eta[c] for c in word), ()))
                for k, (d, word) in induced(ED, Dv).items()
            }
            assert lifted == induced(E, E.section(u)), ("composition", M, w, v)
            DD, _, _, keptD = derive(D, v)
            Du, _, _, keptu = derive(M, u)
            assert [kept[a] for a in keptD] == keptu, ("composition cycles", M, w, v)
            stats["compositions"] += 1


def repeat_link(P):
    for length in range(len(P) - 1, 0, -1):
        for off in range(1, len(P) - length + 1):
            if P[off : off + length] == P[:length]:
                return P[:length]
    return ()


def check_link_vertices(gaps, links, M):
    """Proper suffixes of a gap vertex are gap vertices; H(P) is a vertex (or the root)."""
    vertices = {P for P in gaps if P is not None} | {()}
    for P in vertices:
        for t in range(1, len(P) + 1):
            assert P[t:] in vertices, ("suffix closure", M, P)
    for P in links.values():
        assert P is None or P in vertices, ("link vertex", M)


def check_boundaries(E, ks, w, D, ED, to_orig, gaps, links, eta, stats):
    lo = ks[0]

    def separates(g):
        P = gaps[g]
        if P is None:
            return False  # equal infinite words never separate
        assert P[: len(w)] == w
        return len(w) > len(links[g])

    F = {lo: 0}
    for k in ks[1:]:
        F[k] = F[k - 1] + separates(k - 1)
    # canonical derived column, letters numbered 0.. in complete-return-word order
    for d in range(len(ED.rows)):
        k = to_orig[d]
        rho = to_orig[ED.lf(d)]  # previous visit to the section, same cycle
        assert F[rho] == ED.L[d], ("L_W = F_W(rho_W)", E.words, w)
        assert F[k] == ED.F[d], ("F_W is the sorted derived column", E.words, w)
    assert F[ks[-1]] + 1 == len(eta), ("vocabulary", E.words, w)
    stats["boundary_columns"] += 1


def check_link_recovery(E, gaps, links, stats):
    """Converse: the deepest nonempty prefix W of P at which the two rows keep equal
    sorted codes is H(P) (the root when there is none)."""
    for g, P in enumerate(gaps):
        if P is None or not P:
            continue
        deepest = ()
        for t in range(1, len(P) + 1):
            W = P[:t]
            D, eta, occ, kept = derive(E.words, W)
            ED = EBWT(D)
            ks = E.section(W)
            to_orig = {
                ED.rank[(a, j)]: E.rank[(kept[a], occ[kept[a]][j])]
                for a in range(len(D))
                for j in range(len(D[a]))
            }
            back = {o: d for d, o in to_orig.items()}
            if ED.F[back[g]] == ED.F[back[g + 1]]:
                deepest = W
        assert deepest == links[g], ("link recovery", E.words, P)
        stats["links_recovered"] += 1


# ----------------------------------------------------------------- checks 4-6


def sorted_rotations(T):
    n = len(T)
    TT = T + T
    return sorted(range(n), key=lambda i: TT[i : i + n])


def check_block(T, stats, max_ctx):
    """Non-primitive blocks and the primary-index convention for one block T."""
    n = len(T)
    TT = T + T
    x, q = root(T)
    sa = sorted_rotations(T)
    rowstr = [TT[s : s + n] for s in sa]
    L = [TT[s + n - 1] for s in sa]
    # (4a) column equals the eBWT column of q copies of x
    E = EBWT([tuple(x)] * q)
    assert tuple(L) == tuple(E.L), ("column = eBWT of copies", T)
    # (4b) standard permutation: q cycles, each spelling x
    sp = standard_permutation(L)
    cyc = cycles(sp)
    assert len(cyc) == q, ("cycle count", T)
    F = sorted(L)
    for c in cyc:
        spelled = "".join(F[k] for k in reversed(c))  # LF walks backwards
        assert conjugate(spelled, x), ("cycle spells x", T)
    # (4c) the text's own shift agrees with the standard permutation up to equal rows
    pos_rank = {s: r for r, s in enumerate(sa)}
    for r, s in enumerate(sa):
        true = pos_rank[(s - 1) % n]
        assert rowstr[true] == rowstr[sp[r]], ("shift vs standard", T)
    stats["shift_differs"] += any(pos_rank[(s - 1) % n] != sp[r] for r, s in enumerate(sa))
    # (5a) decoding forward from any row equal to rotation 0 gives T
    psi = [0] * n
    for r, d in enumerate(sp):
        psi[d] = r
    zero_class = [r for r in range(n) if rowstr[r] == T]
    for prim in zero_class:
        out = []
        r = prim
        for _ in range(n):
            out.append(F[r])
            r = psi[r]
        assert "".join(out) == T, ("primary decode", T)
    stats["blocks"] += 1
    stats["nonprimitive_blocks"] += q > 1
    # (4d, 5b-c) derived word of the block, derived primary pair, reconstruction
    for length in range(1, max_ctx + 1):
        for w in {(T * (length // n + 2))[p : p + length] for p in range(n)}:
            occ = [p for p in range(n) if (T * (length // n + 2))[p : p + length] == w]
            Dx, eta_x, _, _ = derive([tuple(x)], tuple(w))
            Dt, eta_t = derive_single(T, w)
            assert eta_t == eta_x and Dt == Dx[0] * q, ("D_w(x^q) = D_w(x)^q", T, w)
            ks = [r for r in range(n) if (rowstr[r] * (length // n + 1))[:length] == w]
            ED = EBWT([Dx[0]] * q)
            assert len(ED.rows) == len(ks)
            for prim in zero_class:
                o = 0
                r = prim
                while r not in ks:
                    r = psi[r]
                    o += 1
                assert o == occ[0], ("offset = first occurrence", T, w)
                jstar = ks.index(r)
                # forward decode of the derived column from jstar, spelled by eta
                dpsi = [0] * len(ED.rows)
                for d in range(len(ED.rows)):
                    dpsi[ED.lf(d)] = d
                S = ()
                d = jstar
                for _ in range(len(ED.rows)):
                    S += eta_x[ED.F[d]]
                    d = dpsi[d]
                assert "".join(S[n - o :] + S[: n - o]) == T, ("reconstruct", T, w)
                assert o < len(eta_x[ED.L[jstar]]) or o == 0, ("offset bound", T, w)
            stats["primary_contexts"] += 1


def derive_single(T, w):
    """D_w of the block T read as one cyclic word (not decomposed into copies)."""
    D, eta, occ, kept = derive([tuple(T)], tuple(w))
    return D[0], eta


def bz2_origptr(block):
    data = bz2.compress(block.encode(), 9)
    bits = int.from_bytes(data[4 : 4 + 15], "big")
    width = 15 * 8
    # 48-bit block magic, 32-bit CRC, 1 randomised bit, then 24-bit origPtr
    assert (bits >> (width - 48)) == 0x314159265359
    return (bits >> (width - 48 - 32 - 1 - 24)) & 0xFFFFFF


def check_libbz2(alphabet, max_len, stats):
    for n in range(1, max_len + 1):
        for t in product(alphabet, repeat=n):
            T = "".join(t)
            if any(T[i : i + 4] == T[i] * 4 for i in range(n - 3)):
                continue  # RLE1 would rewrite the block
            TT = T + T
            sa = sorted_rotations(T)
            rows = [TT[s : s + n] for s in sa]
            ptr = bz2_origptr(T)
            zero = [r for r in range(n) if rows[r] == T]
            assert ptr in zero, ("libbz2 origPtr", T, ptr, zero)
            x, q = root(T)
            stats["libbz2_blocks"] += 1
            if q > 1:
                stats["libbz2_nonprimitive"] += 1
                stats["libbz2_copy_%d_of_%d" % (zero.index(ptr), q)] += 1


def lf_shaped(section, dest, label):
    """True when the first-return map is the standard permutation of its label column:
    each label's rows go, in order, onto a contiguous block of the section."""
    pos = {r: t for t, r in enumerate(sorted(section))}
    by = {}
    for r in sorted(section):
        by.setdefault(label[r], []).append(pos[dest[r]])
    return all(v == list(range(v[0], v[0] + len(v))) for v in by.values())


SMALLEST_NOT_LF = []  # (length, block, context), smallest first


def check_primary_row_sections(alphabet, max_len, stats):
    """Sections I(w) + {row of rotation 0}, primitive blocks, 0 not an occurrence of w."""
    for n in range(2, max_len + 1):
        for t in product(alphabet, repeat=n):
            T = "".join(t)
            if not primitive(T):
                continue
            TT = T + T
            rank = {s: r for r, s in enumerate(sorted_rotations(T))}
            for length in (1, 2, 3):
                for w in {(T * 4)[p : p + length] for p in range(n)}:
                    occ = [p for p in range(n) if (T * 4)[p : p + length] == w]
                    if 0 in occ:
                        continue
                    P = sorted(occ + [0])
                    dest = {}
                    label = {}
                    for j, p in enumerate(P):
                        q = P[j - 1]
                        dest[rank[p]] = rank[q]
                        label[rank[p]] = TT[q : q + ((p - q) % n or n)]
                    stats["primary_row_sections"] += 1
                    if not lf_shaped(set(dest), dest, label):
                        stats["primary_row_not_lf"] += 1
                        if not SMALLEST_NOT_LF or (len(T), T) < SMALLEST_NOT_LF[0][:2]:
                            SMALLEST_NOT_LF[:] = [(len(T), T, w)]


# ----------------------------------------------------------------- driver


def multisets(alphabet, total):
    """Every nonempty multiset of Lyndon words with total length <= total (copies allowed)."""
    ly = lyndon_words(alphabet, total)
    out = []

    def extend(start, budget, chosen):
        if chosen:
            out.append(list(chosen))
        for c in range(start, len(ly)):
            if len(ly[c]) <= budget:
                chosen.append(ly[c])
                extend(c, budget - len(ly[c]), chosen)
                chosen.pop()

    extend(0, total, [])
    return out


def main(quick=False):
    stats = Counter()
    families = [(tuple("ab"), 7 if quick else 10), (tuple("abc"), 5 if quick else 7)]
    for alphabet, total in families:
        for M in multisets(tuple(map(ord, alphabet)), total):
            check_collection(M, stats)
    print("collections (multisets of primitive necklaces):", stats["collections"])
    print(
        "  contexts checked (theorem 1 and 3):",
        stats["contexts"],
        "| several derived cycles:",
        stats["multi_cycle_contexts"],
        "| some cycles dropped:",
        stats["dropped_cycles"],
    )
    print("  compositions checked (theorem 2):", stats["compositions"])
    print("  boundary columns checked (theorem 3):", stats["boundary_columns"])
    # link recovery is quadratic in depth; run it on the smaller families
    for alphabet, total in [(tuple("ab"), 6 if quick else 8), (tuple("abc"), 4 if quick else 5)]:
        for M in multisets(tuple(map(ord, alphabet)), total):
            E = EBWT(M)
            gaps = [E.lcp(k) for k in range(len(E.rows) - 1)]
            links = {k: None if P is None else repeat_link(P) for k, P in enumerate(gaps)}
            check_link_recovery(E, gaps, links, stats)
    print("  links recovered from columns:", stats["links_recovered"])
    for alphabet, max_len in [("ab", 9 if quick else 12), ("abc", 6 if quick else 8)]:
        for n in range(1, max_len + 1):
            for t in product(alphabet, repeat=n):
                check_block("".join(t), stats, max_ctx=3)
    print(
        "blocks (non-primitive and primary index):",
        stats["blocks"],
        "| non-primitive:",
        stats["nonprimitive_blocks"],
        "| block contexts:",
        stats["primary_contexts"],
    )
    print("  blocks whose own shift is not the standard permutation:", stats["shift_differs"])
    for alphabet, max_len in [("ab", 10 if quick else 14), ("abc", 6 if quick else 9)]:
        check_libbz2(alphabet, max_len, stats)
    for alphabet, max_len in [("ab", 9 if quick else 12), ("abc", 6 if quick else 8)]:
        check_primary_row_sections(alphabet, max_len, stats)
    assert SMALLEST_NOT_LF[0][1:] == ("ababb", "b")
    T = "ababb"  # the counterexample, by hand
    rank = {s: r for r, s in enumerate(sorted_rotations(T))}
    assert [rank[p] for p in (0, 1, 3, 4)] == [0, 3, 4, 2]
    print(
        "libbz2 blocks:", stats["libbz2_blocks"], "| non-primitive:", stats["libbz2_nonprimitive"]
    )
    print(
        "  origPtr position within the class of rows equal to rotation 0:",
        dict(
            sorted(
                (k[len("libbz2_") :], v) for k, v in stats.items() if k.startswith("libbz2_copy")
            )
        ),
    )
    print(
        "context section plus primary row:",
        stats["primary_row_sections"],
        "| not an LF:",
        stats["primary_row_not_lf"],
        "| smallest:",
        SMALLEST_NOT_LF[0][1:],
    )
    print("all checks passed")


if __name__ == "__main__":
    main(quick="--quick" in sys.argv)
