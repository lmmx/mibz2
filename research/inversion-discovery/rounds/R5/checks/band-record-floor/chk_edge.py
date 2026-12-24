"""Adversarial exactness cases for R5 band-record-floor's laws (L2 literal law, L3 bands partition segments, maximal-band
coherence, forward band law == Open's sealed bands), as functions of (L, p) only.

Cases:
  captured blocks with p inside a thick run (54: p = run tail; 101: p interior; R4-check list, not the inventor's);
  synthetic: periodic T = u^k (k = 2, 3, 5, 17, 40; index tie order), p forced to the first / last / interior row of a
  thick run, p = 0 and p = n-1, arbitrary L (no text behind it, multi-cycle psi), all-thin L (m = n), all-thick L
  (R = {p}), a pre-RLE1-legal long run (aaaa\\xfb)^k, runs exactly 16 / 17 wide.
For each: Open replay (fsim.open_bands) vs the co-travel law (D-starts, widths, I-starts, word lengths, word bytes by
explicit walk on first AND last row of every band), literal law, bands inside one segment, mixed segments, and the
maximal merge (equal word bytes + contiguous I) never joining bands of different last byte (bucket).
usage: python3 chk_edge.py
"""
from __future__ import annotations

import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/forward-band-sim")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/checks/band-record-floor")
import blocks as B  # noqa: E402
import fsim  # noqa: E402
from chk_brf import cotravel_pairs, forward_returns, run as run_captured  # noqa: E402

LIMIT = 16


class Syn:
    """minimal Block for (L, p)-only functions"""

    def __init__(self, L, p):
        self.L = np.asarray(L, np.uint8)
        self.n = len(self.L)
        self.p = int(p)
        self._c = {}

    def runs(self):
        L = self.L
        head = np.ones(self.n, bool)
        head[1:] = L[1:] != L[:-1]
        st = np.flatnonzero(head)
        ln = np.diff(np.append(st, self.n))
        return st, ln, L[st]

    def open_retained(self, limit=16):
        st, ln, _ = self.runs()
        keep = np.repeat(ln <= limit, ln)
        keep[self.p] = True
        return keep

    def psi(self):
        if "psi" not in self._c:
            self._c["psi"] = np.argsort(self.L, kind="stable").astype(np.int64)
        return self._c["psi"]


def bwt_index_ties(T):
    """cyclic rotation sort, equal rotations by start index (prefix doubling); returns L, p"""
    T = np.asarray(T, np.int64)
    n = len(T)
    rank = T.copy()
    h = 1
    while h < 2 * n:
        key2 = rank[(np.arange(n) + h) % n]
        o = np.lexsort((key2, rank))
        r1, r2 = rank[o], key2[o]
        new = np.concatenate(([0], np.cumsum((r1[1:] != r1[:-1]) | (r2[1:] != r2[:-1]))))
        rank = np.empty(n, np.int64)
        rank[o] = new
        h *= 2
    sa = np.lexsort((np.arange(n), rank))          # ties by index
    L = T[(sa - 1) % n].astype(np.uint8)
    p = int(np.flatnonzero(sa == 0)[0])
    return L, p


def check(b, name):
    n, p, L = b.n, b.p, b.L
    R = b.open_retained(LIMIT)
    m = int(R.sum())
    psi = b.psi()
    F = L[psi]
    zr = np.flatnonzero(R)
    q = np.full(n, -1, np.int64)
    q[zr[np.lexsort((zr, L[zr]))]] = np.arange(m)
    Drank = np.full(n, -1, np.int64)
    Drank[zr] = np.arange(m)
    OB = fsim.open_bands(b)
    ob = sorted(OB["bands"], key=lambda x: x[2])
    I0 = np.array([x[0] for x in ob]); H = np.array([x[1] for x in ob]); D0 = np.array([x[2] for x in ob])
    WL = np.array([len(x[3]) for x in ob])
    z, l, term = forward_returns(R, psi)
    G = q[term]
    same = np.zeros(max(m - 1, 0), bool)
    adj = np.flatnonzero(R[:-1] & R[1:])
    if len(adj):
        a = Drank[adj]
        ct = cotravel_pairs(R, psi, F, adj)
        same[a] = ct & (l[a] == l[a + 1]) & (G[a + 1] == G[a] + 1)
    st = np.concatenate(([0], np.flatnonzero(~same) + 1))
    w = np.diff(np.append(st, m))
    law = bool(len(st) == len(D0) and np.array_equal(st, D0) and np.array_equal(w, H) and np.array_equal(G[D0], I0)
               and np.array_equal(l[D0], WL))

    def walk_word(x):
        out = [int(F[x])]
        y = psi[x]
        while not R[y]:
            out.append(int(F[y])); y = psi[y]
        return bytes(out)

    words_ok = all(walk_word(zr[d]) == wd and walk_word(zr[d + h - 1]) == wd
                   for d, h, wd in zip(D0.tolist(), H.tolist(), [x[3] for x in ob]))
    # segments / literal law
    thick = ~R
    fh = np.ones(n, bool); fh[1:] = (L[1:] != L[:-1]) | (thick[1:] & ~thick[:-1])
    fid = np.full(n, -1, np.int64); fid[thick] = np.cumsum(thick & fh)[thick] - 1
    lab = fid[psi]
    newp = np.ones(n, bool); newp[1:] = (lab[1:] != lab[:-1]) | (F[1:] != F[:-1])
    pidx = np.cumsum(newp) - 1
    xf, xl = zr[D0], zr[D0 + H - 1]
    cs = R & ~np.concatenate(([False], R[:-1])); cid = np.cumsum(cs) - 1
    in_comp = bool(np.array_equal(cid[xf], cid[xl]))
    in_seg = bool(np.array_equal(pidx[xf], pidx[xl]))
    lit = WL == 1
    seg = cid[xf] * (int(pidx.max()) + 1) + pidx[xf]
    sf = np.ones(len(D0), bool); sf[1:] = seg[1:] != seg[:-1]
    sid = np.cumsum(sf) - 1
    bps = np.bincount(sid)
    lawL2 = bool(np.array_equal(lab[xf] < 0, lit) and np.all(bps[np.unique(sid[lit])] == 1))
    mixed = int(len(np.intersect1d(np.unique(sid[lit]), np.unique(sid[~lit]))))
    # maximal merge: D-adjacent bands with equal word bytes and contiguous I; must share the bucket (last byte)
    wb = [x[3] for x in ob]
    merges = [(j) for j in range(len(ob) - 1) if wb[j] == wb[j + 1] and I0[j + 1] == I0[j] + H[j]]
    bucket_ok = all(wb[j][-1] == wb[j + 1][-1] for j in merges)
    # p's own band
    pb = int(np.searchsorted(D0, Drank[p], side="right") - 1)
    return dict(case=name, n=n, p=p, m=m, bands=len(D0), literal=int(lit.sum()), law_eq_open=law, words_ok=words_ok,
                in_comp=in_comp, in_seg=in_seg, literal_law=lawL2, mixed=mixed, merges=len(merges), bucket_ok=bucket_ok,
                p_band_width=int(H[pb]), p_band_wordlen=int(WL[pb]), p_isolated=bool(not R[max(p - 1, 0)] or p == 0) and
                bool(p == n - 1 or not R[min(p + 1, n - 1)]))


def main():
    rng = np.random.default_rng(20261224)
    res = []
    # captured, p inside a thick run
    for i in (54, 101):
        r = run_captured(i)
        b = B.load(i)
        st, ln, _ = b.runs()
        k = int(np.searchsorted(st, b.p, side="right") - 1)
        res.append(dict(case=f"captured {i}", p=b.p, run_width=int(ln[k]), p_offset_in_run=int(b.p - st[k]),
                        **{f: r[f] for f in ("open_ok", "law_eq_open", "word_first_ok", "word_last_ok", "inside_ok",
                                             "band_in_one_seg", "literal_law", "literal_is_whole_segment", "mixed",
                                             "tour_len_ok", "bands", "maximal", "internal")}))
    # periodic u^k with runs inside u
    for k in (2, 3, 5, 17, 40):
        u = np.repeat(rng.integers(97, 101, 120), rng.integers(1, 5, 120))[:300]
        L, p = bwt_index_ties(np.tile(u, k))
        res.append(check(Syn(L, p), f"periodic u^{k} (|u|={len(u)})"))
    # arbitrary L with long runs; p forced to run head / tail / interior / 0 / n-1
    L = np.repeat(rng.integers(0, 6, 3000), rng.integers(1, 40, 3000)).astype(np.uint8)
    st = np.flatnonzero(np.r_[True, L[1:] != L[:-1]]); ln = np.diff(np.append(st, len(L)))
    thickruns = np.flatnonzero(ln > 16)
    j = int(thickruns[len(thickruns) // 2])
    for nm, p in (("head", st[j]), ("tail", st[j] + ln[j] - 1), ("interior", st[j] + ln[j] // 2), ("zero", 0),
                  ("last", len(L) - 1)):
        res.append(check(Syn(L, int(p)), f"arbitrary L, p at thick-run {nm}"))
    # all thin (m = n) and all thick (R = {p})
    L = np.tile(np.arange(5, dtype=np.uint8), 400)
    res.append(check(Syn(L, 7), "all thin (alternating bytes)"))
    L = np.repeat(np.array([1, 2, 3, 4, 5, 6], np.uint8), 50)
    res.append(check(Syn(L, 123), "all thick, R = {p}"))
    # runs exactly 16 and 17 wide alternating (LIMIT boundary)
    L = np.repeat(np.tile(np.array([3, 9], np.uint8), 100), np.tile([16, 17], 100))
    res.append(check(Syn(L, 5), "runs 16/17 alternating"))
    # pre-RLE1-legal text with long quartet runs: header + (aaaa \xfb)^k + tail  (BWT of a real text)
    T = np.concatenate((rng.integers(97, 123, 200), np.tile(np.array([97, 97, 97, 97, 251]), 600),
                        rng.integers(97, 123, 200))).astype(np.int64)
    L, p = bwt_index_ties(T)
    res.append(check(Syn(L, p), "RLE1 quartets (aaaa\\xfb)^600"))
    # random text over a small alphabet (single-cycle BWT)
    T = np.repeat(rng.integers(0, 4, 4000), rng.integers(1, 6, 4000))[:12000]
    L, p = bwt_index_ties(T)
    res.append(check(Syn(L, p), "random text, alphabet 4"))
    for r in res:
        print(json.dumps(r), flush=True)


if __name__ == "__main__":
    main()
