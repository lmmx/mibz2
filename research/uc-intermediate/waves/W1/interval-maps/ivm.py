"""Interval-map census of retained sets (E0, exact on captures; T/sa used as ANALYSIS ORACLES only).

For a retained set R' (bool mask over rows, always containing the primary row p) this computes, in R'-rank
(row-order) coordinates, the first-return map Psi_R' and its labelled pieces in three coordinate systems:

  self   : R'-rank -> R'-rank (the only iterable form; what a move structure over Psi_R' must store)
  G'     : R'-rank -> queue rank (L byte of the target, rank among R' rows with that L byte) = Open's "bands"
  Q'     : queue rank -> R'-rank (identity relabelling); pieces = runs of L restricted to R'

plus visits, literal visits, distinct return words D, distinct-word bytes Lambda, LONG visits (> 16 B).
A labelled piece is a maximal run of consecutive domain ranks whose images are consecutive AND whose return
words are equal (64-bit polynomial hash of the word, paired with its length; collision probability for
<= 1e6 words per block is < 1e-7).

Families:
  open      Open's LIMIT-16 retained set (thin maximal L runs + p)
  sep:C     the separator class {x : L[x] = C} + p  (Q' = identity: L restricted to R' is constant)
  nonlit    R \\ LF(R) + p  (Open's non-literal rows = thin-region tails; control for the prior C5 row)

Interval anatomy of Open's R (rows; F = sorted L; LF(R) = F-rows whose psi lies in R):
  kR        maximal row intervals of R
  kLF       maximal row intervals of LF(R), split at F-bucket boundaries
  lit       |R n LF(R)| (literal visits)   thin_regions = |R \\ LF(R)| (non-literal visits)
  lit_law   maximal runs of (R n LF(R)) inside the row sequence restricted to R u LF(R), split at F-bucket
            boundaries.  CLAIM: equals the number of maximal literal bands (bands.py criterion), exactly.
  (family fields) p_self of "open" = labelled self pieces of Psi_R (~ band cap thin run); lit_in_wide = literal
            visits lying in a self piece of width >= 2 (co-travelling with a neighbour)
  thin-sep:C  X = {L = C} n R + p (X subset of R), with R-level induction counts (target_trie)
  sep:C N_frag / cells / chains: backward-induction fragments (sep_trie); N_frag_R@R etc. from target_trie

usage: python3 ivm.py SSET ID [ID ...]   -> one JSON line per block on stdout
"""
from __future__ import annotations

import json
import sys

import numpy as np

sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B  # noqa: E402

P = np.uint64(0x100000001B3)
PINV = np.uint64(pow(int(P), -1, 1 << 64))
SEPS = ['"', ':', ',', '{', '}', '[', ']', 'e', ',:', ',{[', ',{}[]', ',:{}[]', '",:', '",:{}[]']   # separator sets


class Hasher:
    """span hashes over the cyclic text (doubled), h(t, l) = sum_{j<l} (T[t+j]+1) P^j  mod 2^64"""

    def __init__(self, T):
        n = len(T)
        v = np.concatenate([T, T]).astype(np.uint64) + np.uint64(1)
        N = 2 * n + 1
        with np.errstate(over="ignore"):
            pw = np.empty(N, np.uint64); pw[0] = 1; pw[1:] = P
            pw = np.cumprod(pw, dtype=np.uint64)
            ip = np.empty(N, np.uint64); ip[0] = 1; ip[1:] = PINV
            ip = np.cumprod(ip, dtype=np.uint64)
            g = np.zeros(N, np.uint64)
            g[1:] = np.cumsum(v * pw[: 2 * n], dtype=np.uint64)
        self.g, self.ip = g, ip

    def __call__(self, t, l):
        with np.errstate(over="ignore"):
            return (self.g[t + l] - self.g[t]) * self.ip[t]


def first_return(b, mask):
    """R' in row order: self image rank, queue image (byte<<32 | rank), word start time, word length"""
    rows, t, lens = b.tour(mask)                      # tour order
    m = len(rows)
    nxt_row = np.roll(rows, -1)
    srt = np.flatnonzero(mask)                         # R' in row order
    rank = np.full(b.n, -1, np.int64); rank[srt] = np.arange(m)
    r_of = rank[rows]
    Ls = b.L[srt].astype(np.int64)
    o = np.argsort(Ls, kind="stable")
    qr = np.empty(m, np.int64)
    starts = np.searchsorted(Ls[o], np.arange(256))
    qr[o] = np.arange(m) - starts[Ls[o]]
    qrank = np.full(b.n, -1, np.int64); qrank[srt] = qr
    selfn = np.empty(m, np.int64); selfn[r_of] = rank[nxt_row]
    qn = np.empty(m, np.int64); qn[r_of] = qrank[nxt_row] + (b.L[nxt_row].astype(np.int64) << 32)
    wst = np.empty(m, np.int64); wst[r_of] = t
    wl = np.empty(m, np.int64); wl[r_of] = lens
    return srt, selfn, qn, wst, wl


def pieces(img, key):
    """1 + #{k : img[k+1] != img[k]+1 or key[k+1] != key[k]} ; also the piece-start mask"""
    br = np.ones(len(img), bool)
    br[1:] = (img[1:] != img[:-1] + 1) | (key[1:] != key[:-1])
    return int(br.sum()), br


def family(b, mask, H):
    srt, selfn, qn, wst, wl = first_return(b, mask)
    m = len(srt)
    h = H(wst, wl)
    key = h ^ (wl.astype(np.uint64) * np.uint64(0x9E3779B97F4A7C15))
    p_self, br_self = pieces(selfn, key)
    p_g, _ = pieces(qn, key)
    Lr = b.L[srt]
    p_q = 1 + int(np.count_nonzero(Lr[1:] != Lr[:-1]))
    uk, first = np.unique(key, return_index=True)
    D = len(uk)
    Lam = int(wl[first].sum())
    lit = wl == 1
    # width of the self piece containing each rank
    pid = np.cumsum(br_self) - 1
    pw = np.bincount(pid)
    wide = pw[pid] >= 2
    comp = 1 + int(np.count_nonzero(np.diff(srt) != 1))   # maximal row intervals of R'
    return dict(V=m, k=comp, lit=int(lit.sum()), long=int((wl > 16).sum()), long_bytes=int(wl[wl > 16].sum()),
                p_self=p_self, p_G=p_g, p_Q=p_q, D=D, Lam=Lam, max_word=int(wl.max()),
                lit_in_wide=int((lit & wide).sum()), V_in_wide=int(wide.sum()))


def sep_trie(b, seps):
    """Backward-induction census of the separator first-return map (oracle sa/lcp for COUNTING only).

    Every row y lies in exactly one fragment: u(y) = suffix(y) up to and including its first separator byte.
    Rows with equal u form one contiguous SA interval SA(u) (a node of the reversed segment-suffix trie).
    Backward induction visits each fragment once and scans its L-runs (cells); a cell whose L byte is a
    separator is a final (unmerged) piece of Psi_R'; every other cell maps by one LF translation into the
    child fragment b.u.  N_frag = trie nodes, cells = sum_u runs(L | SA(u)), chains = fragments with one
    non-separator cell and no separator cell (pure single-translation steps)."""
    n = b.n
    T, L, sa, lcp = b.T, b.L, b.sa, b.lcp
    isep = np.zeros(256, bool); isep[list(seps)] = True
    pos = np.flatnonzero(isep[T])
    nxt = np.empty(n, np.int64)
    # next separator position >= t (cyclic)
    idx = np.searchsorted(pos, np.arange(n))
    wrap = idx == len(pos)
    nxt[~wrap] = pos[idx[~wrap]]
    nxt[wrap] = pos[0] + n
    d = (nxt - np.arange(n)) + 1                    # |u| for the suffix starting at t
    dy = d[sa]
    same = np.zeros(n, bool)
    same[1:] = (dy[1:] == dy[:-1]) & (lcp[1:] >= dy[1:])
    fstart = ~same
    N_frag = int(fstart.sum())
    cstart = fstart.copy(); cstart[1:] |= (L[1:] != L[:-1])
    cells = int(cstart.sum())
    sep_cells = int((cstart & isep[L]).sum())
    fid = np.cumsum(fstart) - 1
    ncell = np.bincount(fid, weights=cstart, minlength=N_frag)
    nsep = np.bincount(fid, weights=cstart & isep[L], minlength=N_frag)
    chains = int(((ncell == 1) & (nsep == 0)).sum())
    depth = dy[fstart]
    return dict(N_frag=N_frag, cells=cells, sep_cells=sep_cells, chains=chains,
                depth_mean=round(float(depth.mean()), 2), depth_max=int(depth.max()),
                frag_rows_mean=round(n / N_frag, 2))


def target_trie(b, X, R):
    """Backward-induction census for an arbitrary target set X (oracle sa/lcp for COUNTING only).

    tau(y) = steps from row y forward to the first X row (>= 1); w(y) = the tau bytes read on the way.
    A backward-induction fragment is a maximal run, in row order, of rows with equal (tau, w): equal tau and
    lcp >= tau with the previous row.  Full level: N_frag, cells (L-runs inside fragments).  R level: the
    fragments that contain at least one Open-retained row (R) - what an induction that jumps thick regions
    with Open's own bands (G^-1) must still visit - and their R-cells (distinct thin runs inside them),
    plus R-children = sum over R-fragments of distinct non-X L bytes among their R rows (Q^-1 groups)."""
    n = b.n
    L, sa, lcp = b.L, b.sa, b.lcp
    xt = np.sort(sa[np.flatnonzero(X)])              # X times
    t = sa
    idx = np.searchsorted(xt, t, side="right")
    wrap = idx == len(xt)
    nx = np.where(wrap, xt[0] + n, xt[np.minimum(idx, len(xt) - 1)])
    tau = nx - t
    same = np.zeros(n, bool)
    same[1:] = (tau[1:] == tau[:-1]) & (lcp[1:] >= tau[1:])
    fstart = ~same
    N_frag = int(fstart.sum())
    cstart = fstart.copy(); cstart[1:] |= (L[1:] != L[:-1])
    cells = int(cstart.sum())
    fid = np.cumsum(fstart) - 1
    hasR = np.bincount(fid, weights=R, minlength=N_frag) > 0
    NR = int(hasR.sum())
    # R-cells: thin-run pieces inside R-fragments (R rows starting a new (fragment, L-run) cell)
    rcell = cstart & R
    rcell[1:] |= R[1:] & ~R[:-1] & ~cstart[1:]       # R part resumes after a strip inside the same cell
    Rcells = int(rcell.sum())
    # R-children: distinct non-X bytes among each R-fragment's R rows
    rr = np.flatnonzero(R & ~X)
    key = np.unique(fid[rr] * 256 + L[rr].astype(np.int64))
    Rchild = len(key)
    return dict(N_frag=N_frag, cells=cells, N_frag_R=NR, R_cells=Rcells, R_children=Rchild,
                tau_mean=round(float(tau[fstart].mean()), 2))


def anatomy(b, R):
    n = b.n
    psi = b.psi()
    F = b.F()
    lfR = R[psi]                                       # x in LF(R)  <=>  psi(x) in R
    kR = int(R[0]) + int(np.count_nonzero(R[1:] & ~R[:-1]))
    st_lf = lfR.copy(); st_lf[1:] = lfR[1:] & (~lfR[:-1] | (F[1:] != F[:-1]))
    kLF = int(st_lf.sum())
    lit = R & lfR
    U = R | lfR
    idx = np.flatnonzero(U)
    litU = lit[idx]; FU = F[idx]
    st_law = litU.copy(); st_law[1:] = litU[1:] & (~litU[:-1] | (FU[1:] != FU[:-1]))
    law = int(st_law.sum())
    # maximal literal bands by the bands.py criterion (consecutive R-ranks, equal 1-byte words, images +1)
    srt = np.flatnonzero(R)
    Ls = b.L[srt].astype(np.int64)
    # literal row x (R-rank k): word = F[x], image = psi(x) in R; queue coordinate of the image
    o = np.argsort(Ls, kind="stable")
    qr = np.empty(len(srt), np.int64); starts = np.searchsorted(Ls[o], np.arange(256))
    qr[o] = np.arange(len(srt)) - starts[Ls[o]]
    qrank = np.full(n, -1, np.int64); qrank[srt] = qr
    litk = lit[srt]
    img = np.where(litk, qrank[psi[srt]] + (F[srt].astype(np.int64) << 32), -7)
    cont = np.zeros(len(srt), bool)
    cont[1:] = litk[1:] & litk[:-1] & (img[1:] == img[:-1] + 1) & (F[srt][1:] == F[srt][:-1])
    lit_bands = int((litk & ~cont).sum())
    # strips (thick maximal runs; primary split as Open) and the interval lists that define R and LF(R)
    st, ln, by = b.runs()
    ns = int((ln > 16).sum()) + (1 if not R[b.p] or ln[np.searchsorted(st, b.p, 'right') - 1] > 16 else 0)
    thin_regions = int((R & ~lfR).sum())
    return dict(kR=kR, kLF=kLF, lit=int(lit.sum()), thin_regions=thin_regions, lit_law=law,
                lit_bands=lit_bands, strips=int((ln > 16).sum()), thin_runs=int((ln <= 16).sum()), r=len(st))


def one(sset, i):
    b = B.load(i, sset)
    H = Hasher(b.T)
    R = b.open_retained(16)
    out = dict(sset=sset, id=i, n=b.n)
    out["anat"] = anatomy(b, R)
    out["open"] = family(b, R, H)
    for sset_ in SEPS:
        cs = [ord(ch) for ch in sset_]
        mk = np.isin(b.L, cs)
        mk[b.p] = True
        f = family(b, mk, H)
        f.update(sep_trie(b, cs))
        f.update({k + "@R": v for k, v in target_trie(b, mk, R).items() if k in ("N_frag_R", "R_cells", "R_children")})
        out[f"sep:{sset_}"] = f
    for sset_ in [',', ':', ',:', ',{}[]', '"']:
        cs = [ord(ch) for ch in sset_]
        mk = np.isin(b.L, cs) & R
        mk[b.p] = True
        f = family(b, mk, H)
        f.update(target_trie(b, mk, R))
        out[f"thin-sep:{sset_}"] = f
    nl = R & ~R[b.psi()]
    nl[b.p] = True
    out["nonlit"] = family(b, nl, H)
    return out


if __name__ == "__main__":
    sset = sys.argv[1]
    for i in map(int, sys.argv[2:]):
        print(json.dumps(one(sset, i)), flush=True)
