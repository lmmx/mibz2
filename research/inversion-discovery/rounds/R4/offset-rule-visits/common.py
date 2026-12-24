"""Shared helpers for R4 offset-rule-visits (analysis only: sa, lcp, T, isa are ORACLES used to count).

Coordinates (map/open-structure 1.2): R = Open's retained rows (maximal L runs <= 16, plus p); D-rank a = rank
of a row in R (row order).  succ[a] = D-rank of pi_R(row a) = what Open's link for D-rank a holds (links = psi
in D -> D, open-structure 1.6).  ell[a] = length of the forward return word W(a) = T[t_a .. t_succ) (the last
byte of W(a) is L[pi_R row]; census-tour s1).  eqw[a] = W(a) == W(a+1) (content; Open: same code, or equal
inline slots).  Nothing here is a decoder; mechanisms are stated in the .md with their own charged costs.
"""
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

FIT = [9, 57, 99, 143, 178, 206]          # fresh fit blocks (not in R1 visit-lower-bound / cut-orbit / P8 samples)
HELD = [237, 280, 342, 380, 413, 427]     # fresh held-out blocks


class Hasher:
    """2 x 31-bit polynomial hash of T[t .. t+l) (same construction as R1 tourstats.Hasher)."""
    P = (2147483629, 2147483587)
    BASE = (1000003, 999983)

    def __init__(self, T):
        n = len(T)
        self.h = []
        for base, mod in zip(self.BASE, self.P):
            pw = self._powers(base, mod, n)
            ipw = self._powers(pow(base, mod - 2, mod), mod, n)
            H = np.zeros(n + 1, np.uint64)
            H[1:] = np.cumsum((T.astype(np.uint64) * pw[:n]) % np.uint64(mod)) % np.uint64(mod)
            self.h.append((H, ipw, mod))

    @staticmethod
    def _powers(base, mod, n):
        pw = np.ones(n + 1, np.uint64)
        k = 1
        mul = np.uint64(base % mod)
        while k < n + 1:
            mm = min(k, n + 1 - k)
            pw[k:k + mm] = (pw[:mm] * mul) % np.uint64(mod)
            mul = np.uint64((int(mul) * int(mul)) % mod)
            k += mm
        return pw

    def seg(self, t, ln):
        out = []
        for H, ipw, mod in self.h:
            M = np.uint64(mod)
            d = (H[t + ln] + M - H[t]) % M
            out.append((d * ipw[t]) % M)
        return out[0].astype(np.int64) * (1 << 31) + out[1].astype(np.int64)


class Tour:
    """Open's retained set in D coordinates, with the tour from p (oracle layout)."""

    def __init__(self, b, mask=None):
        self.b = b
        n = b.n
        if mask is None:
            mask = b.open_retained()
        self.mask = mask
        self.rows = np.flatnonzero(mask)                 # D-rank -> row
        m = len(self.rows)
        self.m = m
        rank_of = np.full(n, -1, np.int64)
        rank_of[self.rows] = np.arange(m)
        self.rank_of = rank_of
        tr, tt, tl = b.tour(mask)                        # time order
        trk = rank_of[tr]
        self.trk = trk                                   # visit j -> D-rank
        jof = np.empty(m, np.int64)
        jof[trk] = np.arange(m)
        self.jof = jof                                   # D-rank -> visit index (time order)
        self.t = tt[jof]                                 # D-rank -> time
        self.ell = tl[jof]                               # D-rank -> word length
        self.succ = trk[(jof + 1) % m]                   # D-rank -> D-rank of pi_R
        self.dp = int(rank_of[b.p])                      # mark (= 0th visit)
        assert self.jof[self.dp] == 0

    def lcp_adj(self):
        """min lcp over rows (R[a], R[a+1]] = common prefix of rotations at D-adjacent rows"""
        lcp = self.b.lcp.astype(np.int64)
        R = self.rows
        return np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)

    def eqw_adj(self):
        """W(a) == W(a+1) for a in [0, m-1)"""
        lc = self.lcp_adj()
        return (self.ell[:-1] == self.ell[1:]) & (lc >= self.ell[:-1])


def runs_info(b):
    st, ln, by = b.runs()
    r = len(st)
    run_of = np.repeat(np.arange(r), ln)
    off = np.arange(b.n) - st[run_of]
    return st, ln, by, run_of, off


def qstats(v):
    v = np.asarray(v)
    if len(v) == 0:
        return {}
    q = np.percentile(v, [50, 90, 99])
    return dict(n=int(len(v)), mean=round(float(v.mean()), 3), p50=float(q[0]), p90=float(q[1]),
                p99=float(q[2]), max=int(v.max()))
