"""Tour statistics of a retained set R (analysis only; uses the sa/T oracles to lay out the tour).

For R (bool mask over rows, p in R): visits |R|; components k(R) (maximal row intervals);
return words w(x) = T[t .. t'), t' the next R-time; distinct words D, their total length Lambda;
long visits (> 16 B); pieces of the first-return map in R-rank coordinates:
  P_unl : maximal rank runs with g(a) = g(a-1) + 1            (g = rank of pi_R(row of rank a))
  P_lab : additionally the same return word                    (labelled pieces = bands)
  P_adj : additionally row(a) = row(a-1) + 1                   (pieces that never cross a gap of R)
Distinct words are counted with a 2x31-bit polynomial hash plus the length (collision odds ~1e-9 per pair).
"""
import numpy as np

P1, P2 = 2147483629, 2147483587
BASE1, BASE2 = 1000003, 999983


def _powers(base, mod, n):
    pw = np.ones(n + 1, np.uint64)
    k = 1
    mul = np.uint64(base % mod)
    while k < n + 1:
        m = min(k, n + 1 - k)
        pw[k:k + m] = (pw[:m] * mul) % np.uint64(mod)
        mul = np.uint64((int(mul) * int(mul)) % mod)
        k += m
    return pw


class Hasher:
    def __init__(self, T):
        n = len(T)
        self.n = n
        self.h = []
        for base, mod in ((BASE1, P1), (BASE2, P2)):
            pw = _powers(base, mod, n)
            inv = pow(base, mod - 2, mod)
            ipw = _powers(inv, mod, n)
            H = np.zeros(n + 1, np.uint64)
            H[1:] = np.cumsum(T.astype(np.uint64) * pw[:n]) % np.uint64(mod)
            self.h.append((H, ipw, mod))

    def seg(self, t, ln):
        """hash pair of T[t .. t+ln) for arrays t, ln (no wrap: t + ln <= n)"""
        out = []
        for H, ipw, mod in self.h:
            M = np.uint64(mod)
            d = (H[t + ln] + M - H[t]) % M
            out.append((d * ipw[t]) % M)
        return out[0].astype(np.int64), out[1].astype(np.int64)


def stats(b, mask, hasher, long_cut=16):
    n = b.n
    rows_t, t, lens = b.tour(mask)  # in time order; lens = next R-time - t (last one wraps to n)
    # the cyclic tour: the last word runs from t[-1] to n and then T[0 .. t[0]); t[0] = 0 when p in R
    assert t[0] == 0, "p must be retained"
    V = len(rows_t)
    h1, h2 = hasher.seg(t, lens)
    keys = np.stack([lens, h1, h2], axis=1)
    uk, inv = np.unique(keys, axis=0, return_inverse=True)
    inv = inv.ravel()
    D = len(uk)
    Lam = int(uk[:, 0].sum())
    longv = int((lens > long_cut).sum())
    # rank coordinates
    rows_s = np.flatnonzero(mask)
    order = np.argsort(rows_t, kind="stable")  # time-order positions sorted by row
    assert (rows_t[order] == rows_s).all()
    nxt = np.roll(rows_t, -1)  # pi_R(row) for row = rows_t[j]
    g = np.searchsorted(rows_s, nxt[order])
    wk = inv[order]
    cont_g = g[1:] == g[:-1] + 1
    same_w = wk[1:] == wk[:-1]
    adj = rows_s[1:] == rows_s[:-1] + 1
    P_unl = 1 + int((~cont_g).sum())
    P_lab = 1 + int((~(cont_g & same_w)).sum())
    P_adj = 1 + int((~(cont_g & same_w & adj)).sum())
    k = 1 + int((~adj).sum())
    # row -> LF coordinates: codomain = rank of LF(pi_R(x)) (the last row before the return) among LF(R)
    lf = b.lf()
    pre = lf[nxt[order]]
    h = np.searchsorted(np.sort(lf[rows_s]), pre)
    cont_h = h[1:] == h[:-1] + 1
    P_rl = 1 + int((~(cont_h & same_w)).sum())
    P_rl_unl = 1 + int((~cont_h).sum())
    P_rl_adj = 1 + int((~(cont_h & same_w & adj)).sum())
    return dict(V=V, k=k, D=D, Lam=Lam, long=longv, maxw=int(lens.max()), P_unl=P_unl, P_lab=P_lab, P_adj=P_adj,
                P_rl=P_rl, P_rl_unl=P_rl_unl, P_rl_adj=P_rl_adj, bytes_long=int(lens[lens > long_cut].sum()))
