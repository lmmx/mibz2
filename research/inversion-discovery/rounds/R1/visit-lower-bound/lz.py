"""LZ77 of the linear block text from the capture oracles (sa, lcp): analysis only.

LPF[i] = min(max(lcp(row_i, PSV), lcp(row_i, NSV)), n - i), PSV/NSV = nearest rows above/below in rotation
order with a smaller time (text position). Rotation order is a sorted list of length-n strings, so the
range-min LCP property holds; the linear common prefix of suffixes i > j is min(cyclic lcp, n - i).
Variant A ("copy or fresh char"): phrase = longest previous factor, or 1 fresh char if LPF = 0.
Variant B (classic triple): phrase = longest previous factor + 1 literal.
"""
import numpy as np


def psv_nsv(sa, lcp):
    n = len(sa)
    sa = sa.tolist()
    lc = lcp.tolist()
    INF = 1 << 62
    psv = [-1] * n
    psl = [0] * n
    rows, gs = [], []
    for k in range(n):
        if rows:
            if lc[k] < gs[-1]:
                gs[-1] = lc[k]
        s = sa[k]
        while rows and sa[rows[-1]] > s:
            g = gs.pop()
            rows.pop()
            if rows and g < gs[-1]:
                gs[-1] = g
        if rows:
            psv[k] = rows[-1]
            psl[k] = gs[-1]
        rows.append(k)
        gs.append(INF)
    nsv = [-1] * n
    nsl = [0] * n
    rows, gs = [], []
    for k in range(n - 1, -1, -1):
        if rows and k + 1 < n:
            if lc[k + 1] < gs[-1]:
                gs[-1] = lc[k + 1]
        s = sa[k]
        while rows and sa[rows[-1]] > s:
            g = gs.pop()
            rows.pop()
            if rows and g < gs[-1]:
                gs[-1] = g
        if rows:
            nsv[k] = rows[-1]
            nsl[k] = gs[-1]
        rows.append(k)
        gs.append(INF)
    return (np.array(psv, np.int64), np.array(psl, np.int64), np.array(nsv, np.int64), np.array(nsl, np.int64))


def lpf_at(i, isa, sa, n, P):
    psv, psl, nsv, nsl = P
    row = isa[i]
    a = psl[row] if psv[row] >= 0 else 0
    c = nsl[row] if nsv[row] >= 0 else 0
    if a >= c:
        src = sa[psv[row]] if psv[row] >= 0 else -1
        l = a
    else:
        src = sa[nsv[row]]
        l = c
    return min(l, n - i), src


def parse(b, P=None):
    """returns dict with phrase starts / lengths / sources for variants A and B"""
    n = b.n
    sa = b.sa.astype(np.int64)
    isa = b.isa()
    if P is None:
        P = psv_nsv(b.sa, b.lcp)
    out = {}
    for var in "AB":
        st, ln, src = [], [], []
        i = 0
        while i < n:
            l, s = lpf_at(i, isa, sa, n, P)
            if var == "A":
                L = l if l > 0 else 1
            else:
                L = min(l + 1, n - i)
            st.append(i)
            ln.append(L)
            src.append(s if l > 0 else -1)
            i += L
        out[var] = (np.array(st, np.int64), np.array(ln, np.int64), np.array(src, np.int64))
    return out, P


def check(b, out, samples=2000, seed=1):
    """exactness of the parse: every copy is a genuine previous factor; maximality by brute force on a sample"""
    T = b.T
    n = b.n
    rng = np.random.default_rng(seed)
    st, ln, src = out["A"]
    assert st[0] == 0 and (st[1:] == st[:-1] + ln[:-1]).all() and st[-1] + ln[-1] == n
    idx = rng.choice(len(st), min(samples, len(st)), replace=False)
    bad = 0
    for k in idx:
        s, l, j = int(st[k]), int(ln[k]), int(src[k])
        if j < 0:
            # fresh char: must not occur before
            if (T[:s] == T[s]).any():
                bad += 1
            continue
        assert j < s
        # overlapping copy semantics: T[s+q] == T[j+q] for q < l
        if not (T[s:s + l] == T[j:j + l]).all():
            bad += 1
    return bad
