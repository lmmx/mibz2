"""Exhaustive checks: derived BWTs on the extended BWT, non-primitive blocks and bzip2's primary index.

Companion to `extended-derived-bwts-and-the-primary-index.md` (6 December 2026). Python 3.9+,
standard library only. Run as `python3 extended_derived_bwt_checks.py`; every claim is an
assertion and the script prints the counts it checked.

Conventions.
- A *multiset* M is a tuple of primitive necklaces (tuples of comparable symbols), listed in a
  fixed order; identical necklaces may repeat. A non-primitive block x^q is the multiset of q
  copies of x. By the Chen-Fox-Lyndon theorem the Lyndon factorisation of a word is a
  non-increasing sequence of Lyndon words, so enumerating all words of length n enumerates every
  multiset of primitive necklaces of total length n exactly once.
- A row is (i, p): necklace i read from offset p, as the infinite periodic word. Rows are ordered
  by that infinite word (the omega-order of the extended BWT), ties between identical copies by
  (i, p). Because necklace order lists copies consecutively, LF (i, p) -> (i, p - 1) is then the
  *stable* ranking of the last column, which is what bzip2's decoder computes.
- Two distinct periodic words with periods a, b that agree on a + b letters are equal (Fine and
  Wilf), so comparing prefixes of length KEY = 2N + 2 decides the omega-order for total length N.
- A context w selects the rows whose infinite word begins with w. Its occurrences in necklace i
  are the offsets of those rows; its return words run from one occurrence to the next in the same
  necklace (the whole necklace when there is one occurrence). Letters of the derived multiset
  are ordered by their complete return words r + w.
"""

from bisect import bisect_left
from collections import Counter, defaultdict
from itertools import product
import bz2


# ---------------------------------------------------------------- words and the extended BWT


def lyndon_factors(s):
    """Duval's algorithm: the non-increasing Lyndon factorisation of s."""
    s = tuple(s)
    n = len(s)
    i = 0
    out = []
    while i < n:
        j, k = i + 1, i
        while j < n and s[k] <= s[j]:
            k = i if s[k] < s[j] else k + 1
            j += 1
        while i <= k:
            out.append(s[i : i + j - k])
            i += j - k
    return tuple(out)


def primitive(x):
    n = len(x)
    return not any(n % d == 0 and x == x[:d] * (n // d) for d in range(1, n))


def conjugate(x, y):
    return len(x) == len(y) and any(tuple(x[p:] + x[:p]) == tuple(y) for p in range(len(x)))


def omega(M, row, length):
    i, p = row
    x = M[i]
    m = len(x)
    return tuple(x[(p + t) % m] for t in range(length))


class EBWT:
    """Extended BWT of a multiset of primitive necklaces, in explicit rows."""

    def __init__(self, M):
        self.M = M = tuple(tuple(x) for x in M)
        self.N = N = sum(map(len, M))
        self.K = 2 * N + 2
        rows = [(i, p) for i, x in enumerate(M) for p in range(len(x))]
        self.key = {r: omega(M, r, self.K) for r in rows}
        self.rows = sorted(rows, key=lambda r: (self.key[r], r))
        self.rank = {r: j for j, r in enumerate(self.rows)}

    def lf(self, row):
        i, p = row
        return (i, (p - 1) % len(self.M[i]))

    def last(self):
        return [self.M[i][(p - 1) % len(self.M[i])] for i, p in self.rows]

    def section(self, w):
        w = tuple(w)
        if len(w) <= self.K:
            return [r for r in self.rows if self.key[r][: len(w)] == w]
        return [r for r in self.rows if omega(self.M, r, len(w)) == w]


def stable_lf(column):
    """Standard permutation of a last column: row -> row of its predecessor rotation."""
    order = sorted(range(len(column)), key=lambda j: (column[j], j))
    lf = [0] * len(column)
    for target, source in enumerate(order):
        lf[source] = target
    return lf


def derive(E, w):
    """The derived multiset of E at the context w.

    Returns (rows, D, eta, occ): rows are the w-rows in E's order; D is the derived multiset
    over letter indices (necklaces without w omitted, order kept); eta[letter] is the return
    word; occ[d][j] is the original row of the j-th occurrence in derived necklace d."""
    w = tuple(w)
    M = E.M
    occ_all = []
    for i, x in enumerate(M):
        o = [p for p in range(len(x)) if omega(M, (i, p), len(w)) == w]
        if o:
            occ_all.append((i, o))
    words = {}
    for i, o in occ_all:
        m = len(M[i])
        k = len(o)
        for j, p in enumerate(o):
            d = (o[(j + 1) % k] - p) % m or m
            words[(i, p)] = omega(M, (i, p), d)
    letters = sorted(set(words.values()), key=lambda r: r + w)
    code = {r: c for c, r in enumerate(letters)}
    D = tuple(tuple(code[words[(i, p)]] for p in o) for i, o in occ_all)
    occ = [[(i, p) for p in o] for i, o in occ_all]
    return E.section(w), D, letters, occ


def first_return(E, rows):
    """First return of E's LF to a row set: row -> (destination row, emitted word)."""
    S = set(rows)
    out = {}
    for r in rows:
        q = E.lf(r)
        t = 1
        while q not in S:
            q = E.lf(q)
            t += 1
        out[r] = (q, omega(E.M, q, t))
    return out


def spell(eta, word):
    return tuple(b for c in word for b in eta[c])


# ---------------------------------------------------------------- enumeration


def multisets(alphabet, max_length):
    for n in range(1, max_length + 1):
        for s in product(alphabet, repeat=n):
            yield lyndon_factors(s)


def contexts(E, max_len):
    """Every distinct context of length <= max_len that occurs, as tuples."""
    out = set()
    for r in E.rows:
        k = E.key[r]
        for L in range(1, max_len + 1):
            out.add(k[:L])
    return out


# ---------------------------------------------------------------- 1. derived-BWT theorem


def check_derived(E, w, st):
    rows, D, eta, occ = derive(E, w)
    for x in D:  # Lemma 1, multiset form
        assert primitive(x)
    for a in range(len(D)):
        for b in range(a + 1, len(D)):
            ia, ib = occ[a][0][0], occ[b][0][0]
            assert conjugate(D[a], D[b]) == conjugate(E.M[ia], E.M[ib])
    DE = EBWT(D)
    lifted = [occ[d][j] for d, j in DE.rows]
    assert lifted == rows  # (1) same rows in the same order
    col = DE.last()
    lf = stable_lf(col)
    fr = first_return(E, rows)
    for r, (d, j) in enumerate(DE.rows):
        dest, word = fr[rows[r]]
        assert dest == rows[lf[r]]  # (2) first return = derived stable LF
        assert word == eta[col[r]]  # (3) emitted word = derived letter
        assert DE.lf((d, j)) == DE.rows[lf[r]]  # ... and the stable LF is the cyclic one
    st["derived"] += 1
    st["derived_rows"] += len(rows)
    st["vanishing_necklaces"] += len(E.M) - len(D)
    st["single_occurrence_necklaces"] += sum(len(x) == 1 for x in D)
    return rows, D, eta, occ, DE


# ---------------------------------------------------------------- 2. composition


def check_composition(E, w, derived, v_max, st):
    rows, D, eta, occ, DE = derived
    for v in contexts(DE, v_max):
        rows_v, Dv, eta_v, occ_v = derive(DE, v)
        u = spell(eta, v) + tuple(w)
        rows_u = E.section(u)
        assert [occ[d][j] for d, j in rows_v] == rows_u  # same rows, same order
        two = first_return(DE, rows_v)
        direct = first_return(E, rows_u)
        for (d, j), ((d2, j2), word) in two.items():
            dest, bytes_ = direct[occ[d][j]]
            assert dest == occ[d2][j2] and bytes_ == spell(eta, word)
        st["composition"] += 1


# ---------------------------------------------------------------- 3. branching inside return words


def check_branching(E, w, derived, ext_max, st):
    rows, D, eta, occ, DE = derived
    k = len(rows)
    for x in contexts(E, len(w) + ext_max):
        if len(x) <= len(w) or x[: len(w)] != tuple(w):
            continue
        xs = set(E.section(x))
        if not xs or len(xs) == k:
            continue
        U = [(d, j) for d in range(len(D)) for j in range(len(D[d])) if occ[d][j] in xs]
        ranks = sorted(DE.rank[u] for u in U)
        assert ranks == list(range(ranks[0], ranks[0] + len(ranks)))  # (a) contiguous
        two = first_return(DE, U)
        direct = first_return(E, E.section(x))
        for (d, j), ((d2, j2), word) in two.items():  # (c) = D_x
            dest, bytes_ = direct[occ[d][j]]
            assert dest == occ[d2][j2] and bytes_ == spell(eta, word)
        assert sorted(occ[d][j] for d, j in U) == sorted(xs)
        # (b) cover U by maximal derived contexts that stay inside U
        Us = set(U)
        pieces = set()
        for u in U:
            L = 1
            while not all(r in Us for r in DE.rows if DE.key[r][:L] == DE.key[u][:L]):
                L += 1
            pieces.add(DE.key[u][:L])
        st["branching"] += 1
        st["branching_union" if len(pieces) > 1 else "branching_single"] += 1


# ---------------------------------------------------------------- 4. return-boundary theorem


def lcp(a, b):
    i = 0
    while i < min(len(a), len(b)) and a[i] == b[i]:
        i += 1
    return a[:i]


def repeat_link(p):
    for length in range(len(p) - 1, 0, -1):
        h = p[:length]
        if any(p[s : s + length] == h for s in range(1, len(p) - length + 1)):
            return h
    return ()


def check_return_boundary(E, st):
    """Links on finite gaps + per-first-letter first-return permutations determine every
    canonical column; copies (infinite gaps) never separate."""
    n = len(E.rows)
    K = E.K
    keys = [E.key[r] for r in E.rows]
    gaps = []  # None marks identical adjacent rows (copies)
    for a, b in zip(keys, keys[1:]):
        gaps.append(None if a == b else lcp(a, b))
    finite = [g for g in gaps if g is not None]
    assert all(len(g) < K - 1 for g in finite)  # Fine-Wilf bound: LCPs stay well inside the key
    nodes = set(finite) | {()}
    links = {p: repeat_link(p) for p in nodes}
    for p in nodes:
        sufs = [p[s:] for s in range(1, len(p) + 1)]
        assert all(z in nodes for z in sufs)  # suffixes are branching
        assert links[p] == max((lcp(p, z) for z in sufs), key=len, default=())
        assert links[p] in nodes and (not p or len(links[p]) < len(p))
        act = sorted(sufs)
        j = bisect_left(act, p)  # preorder neighbours
        assert links[p] == max((lcp(p, z) for z in act[max(0, j - 1) : j + 1]), key=len, default=())

    # Contexts: every prefix of a finite gap, and one minimal context per tie class.
    ctxs = {p[:L] for p in finite for L in range(1, len(p) + 1)}
    r = 0
    while r < n:
        s = r
        while s + 1 < n and gaps[s] is None:
            s += 1
        left = len(gaps[r - 1]) if r > 0 else 0
        right = len(gaps[s]) if s < n - 1 else 0
        ctxs.add(keys[r][: 1 + max(left, right)])
        r = s + 1

    # Item 2: for each first letter, the first-return permutation of LF on its rows (backward).
    pred = {}
    for c in {k[0] for k in keys}:
        C = [x for x in E.rows if E.key[x][0] == c]
        for x, (dest, _) in first_return(E, C).items():
            pred[E.rank[x]] = E.rank[dest]

    observed_links = dict.fromkeys(nodes, ())
    columns = {}
    vocab_sum = 0
    for w in ctxs:
        rows, D, eta, occ = derive(E, w)
        DE = EBWT(D)
        direct = DE.last()
        k = len(rows)
        lo = E.rank[rows[0]]
        assert [E.rank[x] for x in rows] == list(range(lo, lo + k))
        # converse half: stable ranking of the canonical column = induced first return
        lf = stable_lf(direct)
        for t in range(k):
            q = pred[lo + t]
            while not lo <= q < lo + k:
                q = pred[q]
            assert lf[t] == q - lo
        # outgoing codes F_W from the gap markers
        out = [0]
        for g in range(lo, lo + k - 1):
            P = gaps[g]
            equal = True if P is None else len(w) <= len(links[P])
            out.append(out[-1] + (not equal))
            a, b = DE.rows[g - lo], DE.rows[g - lo + 1]
            same = D[a[0]][a[1]] == D[b[0]][b[1]]
            assert equal == same
            if P is not None and same and len(w) > len(observed_links[P]):
                observed_links[P] = w
            st["gap_tests"] += 1
        # L_W(j) = F_W(rho_W(j)): previous visit inside the section's own necklace cycle
        predicted = [None] * k
        for t in range(k):
            q = pred[lo + t]
            while not lo <= q < lo + k:
                q = pred[q]
            predicted[t] = out[q - lo]
        assert predicted == direct
        columns[w] = (lo, k, tuple(direct))
        if w in nodes:
            vocab_sum += len(eta) - 1
    # vocabulary sizes by one bottom-up traversal of the links
    delta = Counter()
    for p, weight in Counter(finite).items():
        delta[p] += weight
        delta[links[p]] -= weight
    for p in sorted(nodes - {()}, key=len, reverse=True):
        assert 1 + delta[p] == len(set(columns[p][2]))
        parent = max((z for z in nodes if len(z) < len(p) and p[: len(z)] == z), key=len)
        delta[parent] += delta[p]
    assert observed_links == links
    st["rb_texts"] += 1
    st["rb_columns"] += len(ctxs)
    st["rb_copy_gaps"] += gaps.count(None)
    # family signature: the distinct sections with their canonical columns
    fam = {}
    for lo, k, col in columns.values():
        assert fam.setdefault((lo, k), col) == col
    return tuple(sorted(fam.items()))


# ---------------------------------------------------------------- 5. bzip2's primary index


def block_bwt(B):
    """bzip2's transform of one (post-RLE1) block: all cyclic rotations sorted, ties by
    position; the primary index is the row of rotation 0. As a multiset this is the eBWT of
    q copies of the primitive root x of B = x^q, with rows (copy t, p) = position p + t|x|."""
    n = len(B)
    rows = sorted(range(n), key=lambda p: (B[p:] + B[:p], p))
    return [B[p - 1] for p in rows], rows.index(0), rows


def bzip2_walk(column, start, steps):
    """bzip2's forward decode: follow the inverse of the stable LF, emitting first-column bytes."""
    lf = stable_lf(column)
    inv = [0] * len(column)
    for r, t in enumerate(lf):
        inv[t] = r
    first = sorted(column)
    out = []
    r = start
    for _ in range(steps):
        out.append(first[r])
        r = inv[r]
    return out


def derived_primary(B, w, prim=None):
    """Transport the primary index to the section of w: (derived row, byte offset delta).
    `prim` defaults to the first copy of rotation 0; any row whose rotation equals B is valid."""
    column, first_copy, rows = block_bwt(B)
    prim = first_copy if prim is None else prim
    n = len(B)
    w = tuple(w)
    sect = [r for r, p in enumerate(rows) if tuple((B + B + B)[p : p + len(w)]) == w]
    if not sect:
        return None
    lo, k = sect[0], len(sect)
    assert sect == list(range(lo, lo + k))
    lf = stable_lf(column)
    r, delta = prim, 0
    while not lo <= r < lo + k:
        r = lf[r]
        delta += 1
    return r - lo, delta, lo, k


def check_primary(B, st):
    """Decoding the derived column from the transported primary and rotating by delta
    reproduces the block, for every context; periodic blocks included."""
    B = tuple(B)
    n = len(B)
    column, _, rows = block_bwt(B)
    copies = [r for r, p in enumerate(rows) if B[p:] + B[:p] == B]
    for prim in copies:
        assert bzip2_walk(column, prim, n) == list(B)
    root = next(B[:d] for d in range(1, n + 1) if n % d == 0 and B == B[:d] * (n // d))
    q = n // len(root)
    E = EBWT((root,) * q)
    assert E.last() == column  # the block BWT is the eBWT of q copies
    assert [E.key[r] for r in E.rows] == [omega((B,), (0, p), E.K) for p in rows]
    for w in contexts(E, 3):
        _, D, eta, occ = derive(E, w)
        DE = EBWT(D)
        dcol = DE.last()
        for prim in copies:  # every copy, so bzip2's choice too
            pi, delta, lo, k = derived_primary(B, w, prim)
            S = spell(eta, bzip2_walk(dcol, pi, k))
            assert len(S) == n and S[delta:] + S[:delta] == B
            assert delta < len(eta[sorted(dcol)[pi]])  # delta lies inside the outgoing word
            st["primary"] += 1
    st["primary_blocks"] += 1
    st["periodic_blocks"] += q > 1


def primary_within_first_letter(B):
    """pi_W for W inside the primary's first-letter section is a function of that section's
    cyclic order and the primary row alone."""
    B = tuple(B)
    column, prim, rows = block_bwt(B)
    E = EBWT((B,)) if primitive(B) else None
    if E is None:
        return 0
    c = B[0]
    C = [r for r, p in enumerate(rows) if B[p] == c]
    lo_c = C[0]
    # cyclic order on C: first return of LF to C, read from C's canonical column
    rowsC, D, eta, occ = derive(E, (c,))
    lfC = stable_lf(EBWT(D).last())
    checked = 0
    for w in contexts(E, 4):
        if w[0] != c:
            continue
        pi, delta, lo, k = derived_primary(B, w)
        r = prim - lo_c
        while not lo <= r + lo_c < lo + k:
            r = lfC[r]
        assert r + lo_c - lo == pi
        checked += 1
    return checked


def primary_outside_counterexample(max_len):
    """Pairs of primitive blocks with the same nonempty-section family and the same primary row
    whose transported primaries differ at a section (compared by row interval). Returns the
    number of such pairs inside and outside the primary's first-letter section, and the first
    example outside."""
    seen = defaultdict(list)
    inside = outside = 0
    example = None
    for n in range(2, max_len + 1):
        for s in product("abc", repeat=n):
            if not primitive(s):
                continue
            E = EBWT((s,))
            sig = check_return_boundary(E, Counter())
            _, prim, rows = block_bwt(s)
            c_rows = {r for r, p in enumerate(rows) if s[p] == s[0]}
            pis = {}
            for w in contexts(E, n):
                pi, delta, lo, k = derived_primary(s, w)
                pis[(lo, k)] = pi
            for t, tpis in seen[(sig, prim)]:
                for sec, pi in pis.items():
                    if tpis[sec] != pi:
                        if sec[0] in c_rows:
                            inside += 1
                        else:
                            outside += 1
                            example = example or ("".join(t), "".join(s), sec, (tpis[sec], pi))
            seen[(sig, prim)].append((s, pis))
    assert inside == 0
    return outside, example


def check_arbitrary_primary(E, max_ctx, st):
    """Any last column with any origPtr: bzip2 emits n bytes by walking the cycle through
    origPtr, possibly a non-integral number of laps (a malformed block). For each context the
    output is reproduced from the derived column, the transported primary (pi, delta) and the
    spelling dictionary when that cycle meets the section, and is the cycle's own word repeated
    (one self-return exception) when it does not."""
    n = len(E.rows)
    column = E.last()
    for start in range(n):
        ref = bzip2_walk(column, start, n)
        r0 = E.rows[start]
        for w in contexts(E, max_ctx):
            rows, D, eta, occ = derive(E, w)
            if not rows:
                continue
            S = set(rows)
            r, delta = r0, 0
            for _ in range(len(E.M[r0[0]])):
                if r in S:
                    break
                r = E.lf(r)
                delta += 1
            if r not in S:  # cycle disjoint from the section
                x = E.M[r0[0]]
                p = r0[1]
                assert ref == [x[(p + t) % len(x)] for t in range(n)]
                st["arb_disjoint"] += 1
                continue
            DE = EBWT(D)
            lo = E.rank[rows[0]]
            pi = E.rank[r] - lo
            dcol = DE.last()
            lf = stable_lf(dcol)
            inv = [0] * len(dcol)
            for a, b in enumerate(lf):
                inv[b] = a
            first = sorted(dcol)
            out = []
            q = pi
            while len(out) < delta + n:
                out += eta[first[q]]
                q = inv[q]
            assert out[delta : delta + n] == ref
            st["arb_inside" if delta == 0 else "arb_meeting"] += 1
            st["arb_partial_lap"] += n % len(E.M[r0[0]]) != 0


# ---------------------------------------------------------------- 6. the real bzip2 encoder


class _Bits:
    def __init__(self, data):
        self.v = int.from_bytes(data, "big")
        self.n = 8 * len(data)
        self.p = 0

    def get(self, k):
        self.p += k
        return (self.v >> (self.n - self.p)) & ((1 << k) - 1)


def bzip2_block_column(data):
    """Parse a one-block bzip2 stream: (origPtr, last column bytes). Not a general decoder."""
    b = _Bits(data)
    assert b.get(24) == 0x425A68 and b.get(8) in range(0x31, 0x3A)
    assert b.get(48) == 0x314159265359
    b.get(32)
    assert b.get(1) == 0
    orig = b.get(24)
    used = b.get(16)
    seq = []
    for i in range(16):
        if used & (0x8000 >> i):
            bits = b.get(16)
            seq += [16 * i + j for j in range(16) if bits & (0x8000 >> j)]
    alpha = len(seq) + 2
    groups = b.get(3)
    nsel = b.get(15)
    mtf = list(range(groups))
    sels = []
    for _ in range(nsel):
        j = 0
        while b.get(1):
            j += 1
        mtf.insert(0, mtf.pop(j))
        sels.append(mtf[0])
    tables = []
    for _ in range(groups):
        cur = b.get(5)
        lens = []
        for _ in range(alpha):
            while b.get(1):
                cur += -1 if b.get(1) else 1
            lens.append(cur)
        codes = {}
        code = 0
        for L in range(1, 21):
            for s, l in enumerate(lens):
                if l == L:
                    codes[(L, code)] = s
                    code += 1
            code <<= 1
        tables.append(codes)
    out = []
    order = list(seq)
    run = 0
    run_bit = 0
    i = 0
    while True:
        t = tables[sels[i // 50]]
        L = 0
        c = 0
        while (L, c) not in t:
            c = (c << 1) | b.get(1)
            L += 1
        s = t[(L, c)]
        i += 1
        if s <= 1:
            run += (s + 1) << run_bit
            run_bit += 1
            continue
        if run:
            out += [order[0]] * run
            run = 0
            run_bit = 0
        if s == alpha - 1:
            break
        v = order.pop(s - 1)
        order.insert(0, v)
        out.append(v)
    return orig, bytes(out)


def check_real_bzip2(max_len, st):
    """The encoder's column and origPtr match block_bwt; for periodic blocks, record which copy
    of the primary rotation the encoder names."""
    copies = Counter()
    for n in range(1, max_len + 1):
        for s in product(b"ab", repeat=n):
            B = bytes(s)
            if any(B[j : j + 4] == B[j : j + 1] * 4 for j in range(n - 3)):
                continue  # keep RLE1 the identity
            orig, col = bzip2_block_column(bz2.compress(B, 9))
            ref, prim, rows = block_bwt(B)
            assert col == bytes(ref)
            assert (B[rows[orig] :] + B[: rows[orig]]) == B  # origPtr names a copy of rotation 0
            assert bzip2_walk(list(col), orig, n) == list(B)
            root = next(d for d in range(1, n + 1) if n % d == 0 and B == B[:d] * (n // d))
            if root < n:
                tie = [r for r in range(len(rows)) if B[rows[r] :] + B[: rows[r]] == B]
                copies[(tie.index(orig), len(tie))] += 1
            E = EBWT((tuple(B[:root]),) * (n // root))
            for w in contexts(E, 3):
                _, D, eta, _ = derive(E, w)
                pi, delta, lo, k = derived_primary(tuple(B), w, orig)
                S = bytes(spell(eta, bzip2_walk(EBWT(D).last(), pi, k)))
                assert S[delta:] + S[:delta] == B
                st["real_bzip2_transports"] += 1
            st["real_bzip2_blocks"] += 1
    return dict(copies)


# ---------------------------------------------------------------- main


def main():
    st = Counter()

    # Section 1-3 on every multiset of primitive necklaces of small total length.
    for alphabet, L in (("ab", 11), ("abc", 7)):
        for M in multisets(alphabet, L):
            E = EBWT(M)
            assert E.last() and stable_lf(E.last()) == [E.rank[E.lf(r)] for r in E.rows]
            st["multisets"] += 1
            st["with_copies"] += len(set(M)) < len(M)
            for w in contexts(E, 3):
                derived = check_derived(E, w, st)
                check_composition(E, w, derived, 2, st)
                check_branching(E, w, derived, 3, st)
    print(
        "derived/composition/branching:",
        {
            k: st[k]
            for k in (
                "multisets",
                "with_copies",
                "derived",
                "derived_rows",
                "vanishing_necklaces",
                "single_occurrence_necklaces",
                "composition",
                "branching",
                "branching_single",
                "branching_union",
            )
        },
    )

    # Section 4 and the family of a multiset.
    families = defaultdict(set)
    for alphabet, L in (("ab", 12), ("abc", 8)):
        for M in multisets(alphabet, L):
            sig = check_return_boundary(EBWT(M), st)
            families[(alphabet, sum(map(len, M)), sig)].add(len(M))
    mixed = sum(len(v) > 1 for v in families.values())
    single_and_multi = sum(1 in v and len(v) > 1 for v in families.values())
    print(
        "return boundary:",
        {k: st[k] for k in ("rb_texts", "rb_columns", "gap_tests", "rb_copy_gaps")},
    )
    print(
        "families:",
        len(families),
        "with more than one necklace count:",
        mixed,
        "containing a single necklace and a multi-necklace multiset:",
        single_and_multi,
    )
    ex = [EBWT(M) for M in (("abcd",), ("ab", "cd"), ("a", "b", "c", "d"))]
    sigs = {check_return_boundary(E, Counter()) for E in ex}
    assert len(sigs) == 1
    print("abcd, {ab, cd}, {a, b, c, d}: one nonempty-section family")

    # Section 5: the primary index.
    for alphabet, L in (("ab", 12), ("abc", 7)):
        for n in range(1, L + 1):
            for B in product(alphabet, repeat=n):
                check_primary(B, st)
    inside = sum(
        primary_within_first_letter(B)
        for alphabet, L in (("ab", 12), ("abc", 7))
        for n in range(2, L + 1)
        for B in product(alphabet, repeat=n)
    )
    print(
        "primary:",
        {k: st[k] for k in ("primary_blocks", "periodic_blocks", "primary")},
        "determined inside the first-letter section:",
        inside,
    )
    for B, w, want in (("aabbcc", "b", (1, 3)), ("aaccbb", "b", (0, 1))):
        assert derived_primary(tuple(B), tuple(w))[:2] == want
    print(
        "same family and primary row, different transported primary (pairs, example):",
        primary_outside_counterexample(7),
    )

    for alphabet, L in (("ab", 9), ("abc", 6)):
        for M in multisets(alphabet, L):
            check_arbitrary_primary(EBWT(M), 2, st)
    print(
        "arbitrary columns and origPtr:",
        {k: st[k] for k in ("arb_inside", "arb_meeting", "arb_disjoint", "arb_partial_lap")},
    )

    # Section 6: the real encoder.
    print(
        "real bzip2 periodic copies (index in tie class, class size):",
        check_real_bzip2(14, st),
        "blocks:",
        st["real_bzip2_blocks"],
        "transports:",
        st["real_bzip2_transports"],
    )


if __name__ == "__main__":
    main()
