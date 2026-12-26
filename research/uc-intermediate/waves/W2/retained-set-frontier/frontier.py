"""Retained-set frontier census (W2, angle retained-set-frontier). E0: exact counts on captures.

T, sa and lcp are used ONLY as analysis oracles, to COUNT what a defined run-only constructor would do (the
event formulas below are validated against W1's exact run-only constructors fwd_build.py / spi_build.py on
',' - see check_w1.py).  Nothing here is a decoder.

For a retained set X (bool mask over rows, always containing the primary row p) this reports, per block:

  V            |X| (visits of the consumer)
  p_self       labelled pieces of Psi_X in X-rank -> X-rank coordinates (image consecutive AND same word)
  p_G          labelled pieces in X-rank -> (L byte of target, rank among X rows with that L byte) (Open's bands)
  p_Q          pieces of Q' (runs of L restricted to X); Q' = id iff p_Q is ~ 1-3
  D, Lam       distinct return words and their total bytes (the dictionary)
  vis_le16/le32/le64/gt64, bytes_gt64   visit word-length classes (spelling prices)
  E_fwd        forward (psi-direction) constructor events: every row y lies in exactly one cell = a maximal run
               of row-adjacent rows with equal step k (steps since the origin X row), equal prefix (the k bytes
               read since the origin), consecutive origin X-ranks, the same psi piece (= same L run of psi(y))
               and the same X membership of psi(y).  This is the event count of fwd_build.py generalised to an
               arbitrary X (cut at lfst boundaries, translate, extend the prefix trie node, final on landing in X).
  nodes_fwd    prefix-trie nodes = distinct prefixes (length k+1) over all rows (one append per node)
  E_bwd        backward (LF-direction) origin-tracked cells: maximal row runs with equal (tau, word to the next
               X row) [one fragment], equal L byte [one L run], equal X membership, consecutive target X-ranks
  N_frag       backward fragments (suffix-trie nodes of the words)
  r            L runs; E_fwd >= r and E_bwd >= max(r, N_frag) (I2)
  E_fwd_thinland / E_fwd_Xland   forward events whose psi image lands in a thin run / lands in X (finals)

usage: python3 frontier.py SSET 'FAMSPEC [FAMSPEC ...]' ID [ID ...]   (space-separated specs, or @file)   -> one JSON line per (block, family)
FAMSPEC (see families()):
  open                    Open's LIMIT-16 R (thin maximal runs + p)
  sep:<chars>             {L in chars} + p                      (W1 SPI classes)
  hyb:<chars>/<rule>      sep rows + Open thin rows selected by <rule> (bytes:<hex..>, w>=K, w<=K, fb:<hex..>)
  heads                   run heads (toehold rows) + p
  sepheads:<chars>        sep rows + heads of non-sep runs of width >= 2 (thin) ...
  cap:<chars>/<K>         sep rows + rows at depth k = K, 2K, .. after the last sep row (depth-capped words)
  sepx:<hex>              byte class given in hex
  str:<string>            rows whose suffix is preceded by <string> (multi-byte string separator; oracle mask)
  comp:<chars>            composition: Psi_X induced from Psi_R', R' = R u X (Open's R plus the sep rows);
                          reports E_comp = forward induction cells at R' level (cut at Psi_R' self pieces)
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B  # noqa: E402

P = np.uint64(0x100000001B3)
PINV = np.uint64(pow(int(P), -1, 1 << 64))
GOLD = np.uint64(0x9E3779B97F4A7C15)


class Hasher:
    """h(t, l) = sum_{j<l} (T[t+j]+1) P^j mod 2^64 over the doubled text (t + l <= 2n)"""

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


class Ctx:
    def __init__(self, b):
        self.b = b
        self.n = b.n
        self.sa = b.sa
        self.lcp = b.lcp
        self.L = b.L
        self.H = Hasher(b.T)
        self.psi = b.psi()
        st, ln, by = b.runs()
        self.st, self.ln, self.by = st, ln, by
        self.runid = np.repeat(np.arange(len(st)), ln)
        self.thinrow = np.repeat(ln <= 16, ln)
        self.R = b.open_retained(16)
        self.r = len(st)


def wkey(H, t, l):
    with np.errstate(over="ignore"):
        return H(t, l) ^ (l.astype(np.uint64) * GOLD)


def pieces(img, key):
    br = np.ones(len(img), bool)
    br[1:] = (img[1:] != img[:-1] + 1) | (key[1:] != key[:-1])
    return int(br.sum()), br


def census(c: Ctx, X, want_bwd=True):
    n, sa, L, H, psi = c.n, c.sa, c.L, c.H, c.psi
    X = X.copy(); X[c.b.p] = True
    xr = np.flatnonzero(X)
    V = len(xr)
    rank = np.full(n, -1, np.int64); rank[xr] = np.arange(V)
    xt = sa[xr]
    o = np.argsort(xt, kind="stable")
    trows, tt = xr[o], xt[o]                          # tour order; tt[0] == 0 (p)
    assert tt[0] == 0
    wl_t = np.diff(np.append(tt, n))
    wl = np.empty(V, np.int64); wl[o] = wl_t          # per X row, row order
    nxt_t = np.roll(trows, -1)
    selfn = np.empty(V, np.int64); selfn[o] = rank[nxt_t]
    key = wkey(H, xt, wl)
    p_self, _ = pieces(selfn, key)
    # G' coordinates: (L byte of target, rank among X rows with that L byte)
    Lx = L[xr].astype(np.int64)
    oo = np.argsort(Lx, kind="stable")
    starts = np.searchsorted(Lx[oo], np.arange(256))
    qr = np.empty(V, np.int64); qr[oo] = np.arange(V) - starts[Lx[oo]]
    tgt_row = np.empty(V, np.int64); tgt_row[o] = nxt_t
    qimg = qr[rank[tgt_row]] + (L[tgt_row].astype(np.int64) << 32)
    p_G, _ = pieces(qimg, key)
    p_Q = 1 + int(np.count_nonzero(Lx[1:] != Lx[:-1]))
    uk, first = np.unique(key, return_index=True)
    D = len(uk)
    Lam = int(wl[first].sum())
    out = dict(V=V, p_self=p_self, p_G=p_G, p_Q=p_Q, D=D, Lam=Lam, max_word=int(wl.max()),
               vis_le16=int((wl <= 16).sum()), vis_le32=int(((wl > 16) & (wl <= 32)).sum()),
               vis_le64=int(((wl > 32) & (wl <= 64)).sum()), vis_gt64=int((wl > 64).sum()),
               bytes_gt64=int(wl[wl > 64].sum()), lit=int((wl == 1).sum()), r=c.r,
               X_thin_rows=int((X & c.thinrow).sum()), X_thick_rows=int((X & ~c.thinrow).sum()))
    # ---- forward events (origin = last X row at or before y in the tour) ----
    idx = np.searchsorted(tt, sa, side="right") - 1
    k = sa - tt[idx]
    orank = rank[trows[idx]]
    h = H(tt[idx], k)
    J = c.runid[psi]
    land = X[psi]
    cont = np.zeros(n, bool)
    cont[1:] = (k[1:] == k[:-1]) & (h[1:] == h[:-1]) & (orank[1:] == orank[:-1] + 1) & (J[1:] == J[:-1]) \
        & (land[1:] == land[:-1])
    head = ~cont
    out["E_fwd"] = int(head.sum())
    out["E_fwd_Xland"] = int((head & land).sum())
    out["E_fwd_thinland"] = int((head & c.thinrow[psi]).sum())
    out["E_fwd_step0"] = int((head & (k == 0)).sum())
    out["E_fwd_lit"] = int((head & (k == 0) & land).sum())          # literal finals (one-byte words) at step 0
    kp = k + 1
    nk = wkey(H, tt[idx], kp)
    out["nodes_fwd"] = int(len(np.unique(nk)))
    out["depth_max"] = int(k.max()) + 1
    if want_bwd:
        idx2 = np.searchsorted(tt, sa, side="right")
        wrap = idx2 == V
        nx = np.where(wrap, n, tt[np.minimum(idx2, V - 1)])
        tau = nx - sa
        trow2 = np.where(wrap, trows[0], trows[np.minimum(idx2, V - 1)])
        tg = rank[trow2]
        lcp = c.lcp
        same = np.zeros(n, bool)
        same[1:] = (tau[1:] == tau[:-1]) & (lcp[1:] >= tau[1:])
        out["N_frag"] = int(n - same.sum())
        cb = same.copy()
        cb[1:] &= (L[1:] == L[:-1]) & (X[1:] == X[:-1]) & (tg[1:] == tg[:-1] + 1)
        out["E_bwd"] = int(n - cb.sum())
    return out


def comp(c: Ctx, X):
    """Composition: R' = R u X; Psi_X induced from Psi_R' by forward induction at R' level.

    Every R' row y is processed once, at R'-step k' (number of R' rows passed since its origin X row along the
    tour), in a cell = maximal run of consecutive R'-ranks with equal k', equal prefix (bytes since origin),
    consecutive origin X-ranks, the same labelled self piece of Psi_R' and the same X membership of its Psi_R'
    image.  E_comp counts those cells (the induction's interval events)."""
    n, sa, H = c.n, c.sa, c.H
    X = X.copy(); X[c.b.p] = True
    Rp = c.R | X
    rr = np.flatnonzero(Rp)
    Vr = len(rr)
    rk = np.full(n, -1, np.int64); rk[rr] = np.arange(Vr)
    rt = sa[rr]
    o = np.argsort(rt, kind="stable")
    trr, ttr = rr[o], rt[o]
    wl_t = np.diff(np.append(ttr, n))
    wl = np.empty(Vr, np.int64); wl[o] = wl_t
    nx = np.roll(trr, -1)
    selfn = np.empty(Vr, np.int64); selfn[o] = rk[nx]
    key = wkey(H, rt, wl)
    pR, br = pieces(selfn, key)
    pid = np.cumsum(br) - 1                          # Psi_R' piece of each R' rank
    # tour position (in R' tour) of each R' row; origin = last X row at or before it
    tpos = np.empty(Vr, np.int64); tpos[o] = np.arange(Vr)
    isX_t = X[trr]
    last_x = np.maximum.accumulate(np.where(isX_t, np.arange(Vr), -1))
    assert last_x[0] == 0
    org_tpos = last_x[tpos]                          # per R' rank
    kq = tpos - org_tpos
    xr = np.flatnonzero(X)
    xrank = np.full(n, -1, np.int64); xrank[xr] = np.arange(len(xr))
    org_row = trr[org_tpos]
    orank = xrank[org_row]
    t0 = sa[org_row]
    h = H(t0, rt - t0)
    landX = np.empty(Vr, bool); landX[o] = X[nx]
    cont = np.zeros(Vr, bool)
    cont[1:] = (kq[1:] == kq[:-1]) & (h[1:] == h[:-1]) & (orank[1:] == orank[:-1] + 1) & (pid[1:] == pid[:-1]) \
        & (landX[1:] == landX[:-1])
    # thin R' rows not in X (the rows an induction must pass through)
    return dict(Vr=Vr, p_self_R=pR, E_comp=int(Vr - cont.sum()), Rp_notX=int((Rp & ~X).sum()),
                thin_runs=int((c.ln <= 16).sum()))


def hexset(s):
    return [int(s[i:i + 2], 16) for i in range(0, len(s), 2)]


def mask_for(c: Ctx, spec: str):
    L = c.L
    if spec == "open":
        return c.R.copy()
    if spec == "heads":
        X = np.zeros(c.n, bool); X[c.st] = True
        return X
    kind, rest = spec.split(":", 1)
    if kind == "sep":
        return np.isin(L, [ord(ch) for ch in rest])
    if kind == "sepx":                          # byte class given in hex
        return np.isin(L, hexset(rest))
    if kind == "str":                           # rows whose suffix is preceded by the string rest (oracle mask)
        s_ = np.frombuffer(rest.encode(), np.uint8)
        T = c.b.T
        ok = np.ones(c.n, bool)
        for j in range(len(s_)):
            ok &= T[(c.sa - len(s_) + j) % c.n] == s_[j]
        return ok
    if kind == "sepheads":                      # sep rows + one head row per non-sep run
        S = np.isin(L, [ord(ch) for ch in rest])
        X = S.copy(); X[c.st] = True
        return X
    if kind == "hyb":
        chars, rule = rest.rsplit("/", 1)
        S = np.isin(L, [ord(ch) for ch in chars])
        thin_run = c.ln <= 16
        if rule.startswith("bytes="):
            sel = thin_run & np.isin(c.by, hexset(rule[6:]))
        elif rule.startswith("w>="):
            sel = thin_run & (c.ln >= int(rule[3:]))
        elif rule.startswith("w<="):
            sel = thin_run & (c.ln <= int(rule[3:]))
        elif rule.startswith("fb="):             # thin runs whose rows lie in F-buckets (first suffix byte) in set
            F = np.sort(L, kind="stable")
            Frun = F[c.st]
            sel = thin_run & np.isin(Frun, hexset(rule[3:]))
        elif rule == "all":
            sel = thin_run
        else:
            raise ValueError(rule)
        return S | np.repeat(sel, c.ln)
    if kind == "cap":
        chars, K = rest.rsplit("/", 1)
        K = int(K)
        S = np.isin(L, [ord(ch) for ch in chars]); S[c.b.p] = True
        st_ = np.sort(c.sa[S])
        idx = np.searchsorted(st_, c.sa, side="right") - 1
        kS = c.sa - st_[idx]
        return S | (kS % K == 0)
    raise ValueError(spec)


if __name__ == "__main__":
    sset = sys.argv[1]
    specs = sys.argv[2].split() if not sys.argv[2].startswith("@") else open(sys.argv[2][1:]).read().split()
    for i in map(int, sys.argv[3:]):
        if sset == "x1":
            assert i < 117, "TRAIN only"
        else:
            assert i % 50 == 0, "DEV only"
        b = B.load(i, sset)
        c = Ctx(b)
        for spec in specs:
            t0 = time.time()
            if spec.startswith("comp:"):
                X = np.isin(c.L, [ord(ch) for ch in spec[5:]])
                res = comp(c, X)
                res.update(census(c, X, want_bwd=False))
            else:
                X = mask_for(c, spec)
                res = census(c, X)
                if spec.startswith("cap:"):          # pass 1 of a two-pass capped constructor: depth only
                    chars = spec[4:].rsplit("/", 1)[0]
                    S = np.isin(c.L, [ord(ch) for ch in chars]); S[b.p] = True
                    st_ = np.sort(c.sa[S])
                    kS = c.sa - st_[np.searchsorted(st_, c.sa, side="right") - 1]
                    J = c.runid[c.psi]; land = S[c.psi]
                    cont = np.zeros(c.n, bool)
                    cont[1:] = (kS[1:] == kS[:-1]) & (J[1:] == J[:-1]) & (land[1:] == land[:-1])
                    res["E_cap_pass1"] = int(c.n - cont.sum())
            res.update(id=i, sset=sset, fam=spec, n=b.n, sec=round(time.time() - t0, 2))
            print(json.dumps(res), flush=True)
