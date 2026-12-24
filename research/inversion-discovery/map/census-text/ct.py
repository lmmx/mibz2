"""census-text core: vectorised text-side structure from the captures (ANALYSIS ORACLES sa, lcp, T, isa).

Conventions (tools/blocks.py): sa[row] = time t of the rotation at row; lcp[row] = common prefix of the
rotations at rows row-1 and row (0 at row 0), cyclic, capped at n; L[i] = T[sa[i]-1 mod n].

LZ77 here is the standard self-referential LZ factorisation of the LINEAR text T[0..n) in emission order:
phrase at t = longest previous factor LPF[t] = max_{j<t} lcp(T[t..), T[j..)) (overlap allowed), or one literal
when LPF[t] = 0. With rotations, lcp(suffix t, suffix j) = min(rotlcp(t, j), n - t) for every j < t (both
rotations agree with their suffixes on the first n-t bytes), and max_{j<t} rotlcp(t, j) is attained at the
previous/next row in rank order with a smaller time (sorted-list range-min property). So capping at n-t
makes the rotation-SA computation EXACT for the linear parse; there is no cyclic approximation left.
"""
from __future__ import annotations

import numpy as np


def sparse_table(a):
    """lv[j][i] = min(a[i .. i+2^j-1]); len(lv[j]) = len(a) - 2^j + 1"""
    lv = [a]
    h = 1
    while 2 * h <= len(a):
        p = lv[-1]
        lv.append(np.minimum(p[:-h], p[h:]))
        h *= 2
    return lv


def rmq(lv, lo, hi):
    """vectorised min(a[lo..hi]) inclusive, lo <= hi (arrays)"""
    ln = hi - lo + 1
    j = np.floor(np.log2(ln)).astype(np.int64)
    # guard float rounding
    j = np.where((1 << (j + 1)) <= ln, j + 1, j)
    j = np.where((1 << j) > ln, j - 1, j)
    out = np.empty(len(lo), lv[0].dtype)
    for jj in np.unique(j):
        s = np.flatnonzero(j == jj)
        tab = lv[jj]
        out[s] = np.minimum(tab[lo[s]], tab[hi[s] - (1 << jj) + 1])
    return out


def psv_nsv(a, lv):
    """nearest k' < k (psv) and k' > k (nsv) with a[k'] < a[k]; -1 if none. a distinct."""
    n = len(a)
    pos = np.arange(n, dtype=np.int64)  # verified a[pos..k-1] >= a[k]
    for j in reversed(range(len(lv))):
        s = 1 << j
        idx = np.flatnonzero(pos - s >= 0)
        m = lv[j][pos[idx] - s] >= a[idx]
        pos[idx[m]] -= s
    psv = pos - 1
    pos = np.arange(1, n + 1, dtype=np.int64)  # verified a[k+1..pos-1] >= a[k]
    for j in reversed(range(len(lv))):
        s = 1 << j
        idx = np.flatnonzero(pos + s <= n)
        m = lv[j][pos[idx]] >= a[idx]
        pos[idx[m]] += s
    nsv = np.where(pos >= n, -1, pos)
    return psv, nsv


def lpf(sa, lcp):
    """LPF[t] (linear, exact) and the nearest-in-rank earlier source achieving it (SRC[t], -1 if LPF=0),
    plus the rank distance of that source."""
    n = len(sa)
    a = sa.astype(np.int64)
    lv = sparse_table(sa.astype(np.int32))
    psv, nsv = psv_nsv(sa.astype(np.int32), lv)
    del lv
    lvl = sparse_table(lcp.astype(np.int32))
    k = np.arange(n, dtype=np.int64)
    l1 = np.zeros(n, np.int64)
    s = np.flatnonzero(psv >= 0)
    l1[s] = rmq(lvl, psv[s] + 1, k[s]).astype(np.int64)
    l2 = np.zeros(n, np.int64)
    s = np.flatnonzero(nsv >= 0)
    l2[s] = rmq(lvl, k[s] + 1, nsv[s]).astype(np.int64)
    del lvl
    d1 = np.where(psv >= 0, k - psv, n + 1)
    d2 = np.where(nsv >= 0, nsv - k, n + 1)
    take1 = (l1 > l2) | ((l1 == l2) & (d1 <= d2))
    lr = np.where(take1, l1, l2)
    srow = np.where(take1, psv, nsv)
    dist = np.where(take1, d1, d2)
    lr = np.minimum(lr, n - a)  # exact linear cap
    LPF = np.empty(n, np.int64)
    LPF[a] = lr
    SRC = np.full(n, -1, np.int64)
    ok = lr > 0
    SRC[a[ok]] = a[srow[ok]]
    DIST = np.zeros(n, np.int64)
    DIST[a[ok]] = dist[ok]
    return LPF, SRC, DIST


def greedy(L):
    """greedy parse from a per-position copy length (literal when 0): starts, lengths"""
    n = len(L)
    Ll = L.tolist()
    st = []
    t = 0
    while t < n:
        st.append(t)
        t += max(1, Ll[t])
    st = np.array(st, np.int64)
    ln = np.diff(np.append(st, n))
    return st, ln


def lex_parse(sa, lcp, isa):
    """lex-parse (cyclic rotations): at i copy min(lcp[isa[i]], n-i) bytes from the predecessor row's
    rotation sa[isa[i]-1]; literal when 0 (row 0 has no predecessor)."""
    n = len(sa)
    pl = lcp[isa].astype(np.int64)  # PLCP
    pl = np.minimum(pl, n - np.arange(n))
    return greedy(pl)


def rle1_patterns(T):
    """bzip2 RLE1 decode semantics on the pre-RLE1 text: 4 equal bytes then a count byte, then reset.
    returns array of pattern start positions s (pattern bytes s..s+4) and the count values."""
    n = len(T)
    head = np.ones(n, bool)
    head[1:] = T[1:] != T[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    cand = np.flatnonzero(ln >= 4).tolist()
    starts, counts = [], []
    flagged = {}  # stretch index -> True if its first byte is a count byte
    stl, lnl, Tl = st.tolist(), ln.tolist(), T
    work = sorted(set(cand))
    done = set()
    i = 0
    while i < len(work):
        x = work[i]
        i += 1
        if x in done:
            continue
        done.add(x)
        s0, l0 = stl[x], lnl[x]
        if flagged.get(x):
            s0, l0 = s0 + 1, l0 - 1
        c = int(Tl[stl[x]])
        q, rem = divmod(l0, 5)
        for g in range(q):
            starts.append(s0 + 5 * g)
            counts.append(c)
        if rem == 4:
            starts.append(s0 + 5 * q)
            if x + 1 < len(stl):
                counts.append(int(Tl[stl[x + 1]]))
                flagged[x + 1] = True
                if x + 1 in done:
                    raise RuntimeError("order")
                # re-process x+1 with the flag (it may have been a candidate already queued later)
                work.insert(i, x + 1)
            else:
                counts.append(0)  # truncated pattern at block end (not expected)
    o = np.argsort(starts)
    return np.array(starts, np.int64)[o], np.array(counts, np.int64)[o]


def periodic_runs(T, qmax=64, minlen_extra=None):
    """maximal repetitions (exponent >= 2) with smallest period q <= qmax.
    returns list per q of (start, end) arrays for runs whose smallest period is q, and union coverage
    mask; coverage assigned to the smallest q that covers a position (cls array, 0 = uncovered)."""
    n = len(T)
    cls = np.zeros(n, np.int16)
    eqs = {}
    runs = {}
    for q in range(1, qmax + 1):
        eq = T[:-q] == T[q:]
        eqs[q] = eq
        d = np.diff(np.concatenate(([0], eq.view(np.int8), [0])))
        a = np.flatnonzero(d == 1)
        b = np.flatnonzero(d == -1)  # eq True on [a, b)
        keep = (b - a) >= q
        a, b = a[keep], b[keep]
        e = b + q  # run T[a..e) has period q, length >= 2q
        # smallest period q iff no proper divisor d of q is also a period of the whole run
        prim = np.ones(len(a), bool)
        for dv in range(1, q):
            if q % dv:
                continue
            cs = np.concatenate(([0], np.cumsum(eqs[dv], dtype=np.int64)))
            # period dv over T[a..e): eq_dv true on [a, e-dv)
            full = (cs[e - dv] - cs[a]) == (e - dv - a)
            prim &= ~full
        a, e = a[prim], e[prim]
        runs[q] = (a, e)
        if len(a):
            diff = np.zeros(n + 1, np.int64)
            np.add.at(diff, a, 1)
            np.add.at(diff, e, -1)
            cov = np.cumsum(diff[:-1]) > 0
            new = cov & (cls == 0)
            cls[new] = q
    return runs, cls


def brute_lz(T):
    n = len(T)
    t, z, out = 0, 0, []
    b = bytes(T)
    while t < n:
        best = 0
        for j in range(t):
            l = 0
            while t + l < n and b[j + l] == b[t + l]:
                l += 1
            best = max(best, l)
        out.append((t, max(1, best)))
        t += max(1, best)
    return out


def rot_sa_lcp(T):
    n = len(T)
    b = bytes(T) * 2
    sa = sorted(range(n), key=lambda i: b[i:i + n])
    lcp = [0] * n
    for k in range(1, n):
        x, y = sa[k - 1], sa[k]
        l = 0
        while l < n and b[x + l] == b[y + l]:
            l += 1
        lcp[k] = l
    return np.array(sa, np.int64), np.array(lcp, np.int64)


if __name__ == "__main__":
    rng = np.random.default_rng(1)
    for trial in range(300):
        n = int(rng.integers(2, 120))
        sig = int(rng.integers(1, 4))
        T = rng.integers(0, sig, n).astype(np.uint8)
        if trial % 7 == 0:
            T = np.array(list(b"abaababaab" * 13)[:n], np.uint8)
        sa, lcp = rot_sa_lcp(T)
        nonprim = any(lcp[k] >= n for k in range(1, n))
        LPF, SRC, DIST = lpf(sa, lcp)
        st, ln = greedy(LPF)
        ref = brute_lz(T)
        assert [(int(a), int(b)) for a, b in zip(st, ln)] == ref, (trial, nonprim, T)
        # source valid
        for t, l in zip(st, ln):
            if LPF[t] > 0:
                s = SRC[t]
                assert s < t and all(T[s + d] == T[t + d] for d in range(LPF[t]))
    # rle1 check
    T = np.frombuffer(b"xaaaa\x05bbbbb" + b"\x01" * 9 + b"cc", np.uint8)
    s, c = rle1_patterns(T)
    print("rle1 test", s.tolist(), c.tolist())
    # periodic check
    T = np.frombuffer(b"abababab" + b"xyz" + b"aaaa" + b"q", np.uint8)
    runs, cls = periodic_runs(T, 8)
    print({q: (list(map(int, a)), list(map(int, e))) for q, (a, e) in runs.items() if len(a)}, cls.tolist())
    print("self-test ok")
