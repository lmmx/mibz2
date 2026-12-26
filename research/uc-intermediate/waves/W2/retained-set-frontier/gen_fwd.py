"""GENERALISED (W2 retained-set-frontier) copy of W1 interval-maps/fwd_build.py: X is any union of whole L runs
(a per-run flag xrun) plus p, instead of a separator byte class.  Changes: start pieces = X runs; a cell is FINAL
when its landing run is in X (xrun of the landing run), not when its byte is a separator; X-ranks count X runs.
Everything else (cut at lfst boundaries, translate, prefix-trie node per (parent, byte), coalescing, p handling,
spelling check against T) is W1's code unchanged.  Run-only: builds from (runs, p, xrun) only; T read to CHECK.

usage: python3 gen_fwd.py SSET FAMSPEC ID [ID ...]   (FAMSPEC as frontier.py: sep:, hyb:,/w>=8 hyb:,/all open ...)

Original docstring follows.
Forward (psi-direction) exact constructor of the separator first-return map: the P8-type control for SPI.

Input: L runs (start, length, byte) and p only (T read only to CHECK).  X = {x : L[x] in SEP} u {p}.
psi in run form: the runs re-sorted by their LF start lfst tile [0, n); row y in [lfst_j, lfst_j + len_j) has
F[y] = byte_j and psi(y) = st_j + (y - lfst_j).  Forward simulation starts from X as row intervals (separator
runs, and p) carrying their domain X-rank; every step cuts each piece at lfst boundaries (one psi-piece lookup per
cell), translates it, and extends its word prefix by byte_j (forward trie node = (parent, byte)).  A cell whose
byte is a separator lands on X rows: it is FINAL (domain X-ranks, image X-ranks, word).  A cell landing on p (when
p is not a separator row) is cut so that p ends the word.  Adjacent pieces with the same trie node and continuing
domain origin are coalesced.  Counts: forward events (cells over all steps), trie nodes (distinct word
prefixes), final pieces.  The tour from p is spelled and compared with T.

usage: python3 fwd_build.py SSET SEPCHARS ID [ID ...]
"""
from __future__ import annotations

import json
import sys

import numpy as np

sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B  # noqa: E402


def lf_starts(L, st, ln, by):
    nr = len(st)
    cnt = np.bincount(L, minlength=256).astype(np.int64)
    C = np.concatenate(([0], np.cumsum(cnt)))[:256]
    order = np.lexsort((np.arange(nr), by))
    lens_sorted = ln[order].astype(np.int64)
    by_sorted = by[order]
    cs = np.cumsum(lens_sorted) - lens_sorted
    base = np.zeros(256, np.int64)
    first = np.searchsorted(by_sorted, np.arange(256))
    ok = first < nr
    base[by_sorted[first[ok]]] = cs[first[ok]]
    occ = np.empty(nr, np.int64)
    occ[order] = cs - base[by_sorted]
    return C[by] + occ


def build(b, xrun):
    n, p, L = b.n, b.p, b.L
    st, ln, by = b.runs()
    st = st.astype(np.int64); ln = ln.astype(np.int64)
    xrun = np.asarray(xrun, bool)
    lfst = lf_starts(L, st, ln, by)
    oq = np.argsort(lfst)                       # runs in lfst order tile [0, n)
    q_st, q_ln, q_by, q_dst = lfst[oq], ln[oq], by[oq], st[oq]
    sep_run = xrun                               # X runs (generalised)
    xq = xrun[oq]                                # landing run of psi piece j (lfst order) is in X
    pr = int(np.searchsorted(st, p, side="right") - 1)
    p_extra = not sep_run[pr]
    xb = np.cumsum(np.where(sep_run, ln, 0)) - np.where(sep_run, ln, 0)
    # forward fast-forward flag: psi-piece j (lfst order) is "single" when its image rows [dst, dst + len) lie
    # inside one psi-piece of the next step (no cut possible) and do not hold p
    kq = np.searchsorted(q_st, q_dst, side="right") - 1
    fsingle = q_dst + q_ln <= q_st[kq] + q_ln[kq]
    if p_extra:
        fsingle &= ~((q_dst <= p) & (p < q_dst + q_ln))

    def xrank_rows(rows):                        # X-rank of X rows (rows known to be in X)
        ri = np.searchsorted(st, rows, side="right") - 1
        r = xb[ri] + np.where(sep_run[ri], rows - st[ri], 0)
        if p_extra:
            r = r + (rows > p)
        return r

    V = int(np.where(sep_run, ln, 0).sum()) + (1 if p_extra else 0)
    # start pieces: separator runs (+ p) as row intervals with domain origin
    rs = np.flatnonzero(sep_run)
    S = st[rs]; E = st[rs] + ln[rs]
    if p_extra:
        S = np.r_[S, p]; E = np.r_[E, p + 1]
    o = np.argsort(S); S, E = S[o], E[o]
    O = xrank_rows(S)
    Nd = np.full(len(S), -1, np.int64)          # trie node (-1 = empty prefix)
    Jf = np.zeros(len(S), bool)                 # this piece is a deterministic continuation (parent single)
    jumped = 0
    # coalesce adjacent start intervals with continuing origin
    nb, npar = [], []
    fin = []
    events = 0
    steps = 0
    while len(S):
        steps += 1
        # coalesce
        if len(S) > 1:
            cont = np.zeros(len(S), bool)
            cont[1:] = (Nd[1:] == Nd[:-1]) & (E[:-1] == S[1:]) & (O[:-1] + (E[:-1] - S[:-1]) == O[1:])
            head = ~cont
            last = np.r_[np.flatnonzero(head)[1:] - 1, len(S) - 1]
            gid = np.cumsum(head) - 1
            Jf = np.bincount(gid, weights=~Jf, minlength=int(head.sum())) == 0
            S, E, O, Nd = S[head], E[last], O[head], Nd[head]
        # cut at lfst boundaries
        cS, cE, cO, cN, cJ, cF = [], [], [], [], [], []
        while len(S):
            j = np.searchsorted(q_st, S, side="right") - 1
            cut = np.minimum(E, q_st[j] + q_ln[j])
            cS.append(S); cE.append(cut); cO.append(O); cN.append(Nd); cJ.append(j); cF.append(Jf)
            rest = cut < E
            S, E, O, Nd = cut[rest], E[rest], O[rest] + (cut[rest] - S[rest]), Nd[rest]
            Jf = np.zeros(int(rest.sum()), bool)
        S = np.concatenate(cS); E = np.concatenate(cE); O = np.concatenate(cO); Nd = np.concatenate(cN)
        J = np.concatenate(cJ); Jf = np.concatenate(cF)
        # translate
        D = q_dst[J] + (S - q_st[J]); DE = D + (E - S)
        byte = q_by[J].astype(np.int64)
        # cut at p on landing (p ends a word when it is an extra X row)
        if p_extra:
            hit = (D <= p) & (p < DE) & ~xq[J]
            if hit.any():
                k = np.flatnonzero(hit)
                pieces = []
                for i in k:                       # at most a few per step
                    a, e_, s0, o0 = int(D[i]), int(DE[i]), int(S[i]), int(O[i])
                    parts = []
                    if a < p:
                        parts.append((s0, s0 + (p - a), o0, a))
                    parts.append((s0 + (p - a), s0 + (p - a) + 1, o0 + (p - a), p))
                    if p + 1 < e_:
                        parts.append((s0 + (p - a) + 1, s0 + (e_ - a), o0 + (p - a) + 1, p + 1))
                    pieces.append((i, parts))
                keep = np.ones(len(S), bool); keep[k] = False
                Jf = np.r_[Jf[keep], np.zeros(sum(len(pp) for _, pp in pieces), bool)]
                J = np.r_[J[keep], np.concatenate([[J[i]] * len(pp) for i, pp in pieces])]
                addS, addE, addO, addN, addB, addD = [], [], [], [], [], []
                for i, parts in pieces:
                    for (s_, e2, o_, d_) in parts:
                        addS.append(s_); addE.append(e2); addO.append(o_); addN.append(Nd[i]); addB.append(byte[i]); addD.append(d_)
                S = np.r_[S[keep], addS]; E = np.r_[E[keep], addE]; O = np.r_[O[keep], addO]
                Nd = np.r_[Nd[keep], addN]; byte = np.r_[byte[keep], addB]; D = np.r_[D[keep], addD]
                DE = D + (E - S)
        events += len(S)
        jumped += int(Jf.sum())
        # new trie nodes: (parent node, byte)
        key = (Nd + 1) * 256 + byte
        uk, kinv = np.unique(key, return_inverse=True)
        base_id = len(nb)
        nb.extend((uk % 256).tolist()); npar.extend((uk // 256 - 1).tolist())
        Nn = base_id + kinv
        final = xq[J] | (p_extra & (D == p))
        if final.any():
            fin.append((O[final], xrank_rows(D[final]), E[final] - S[final], Nn[final]))
        go = ~final
        Jn = fsingle[J] & ~(p_extra & (D == p))
        S, E, O, Nd, Jf = D[go], DE[go], O[go], Nn[go], Jn[go]
        o = np.argsort(S, kind="stable")
        S, E, O, Nd, Jf = S[o], E[o], O[o], Nd[o], Jf[o]
    dom = np.concatenate([f[0] for f in fin]); img = np.concatenate([f[1] for f in fin])
    w = np.concatenate([f[2] for f in fin]); fw = np.concatenate([f[3] for f in fin])
    o = np.argsort(dom); dom, img, w, fw = dom[o], img[o], w[o], fw[o]
    assert dom[0] == 0 and np.all(dom[1:] == dom[:-1] + w[:-1]) and dom[-1] + w[-1] == V, "domain must tile X"
    mer = np.ones(len(dom), bool)
    mer[1:] = ~((fw[1:] == fw[:-1]) & (img[1:] == img[:-1] + w[:-1]))
    return dict(V=V, fwd_events=events, fwd_jumped=jumped, psi_pieces_single=int(fsingle.sum()), trie_nodes=len(nb), steps=steps, raw_pieces=len(dom),
                max_pieces=int(mer.sum()), words=len(np.unique(fw))), (dom, img, w, fw, np.array(nb), np.array(npar))


def check(b, res, xr_p):
    dom, img, w, fw, nb, npar = res
    V = int(dom[-1] + w[-1])
    nxt = np.empty(V, np.int64); wid = np.empty(V, np.int64)
    for d, i, ww, f in zip(dom.tolist(), img.tolist(), w.tolist(), fw.tolist()):
        nxt[d:d + ww] = np.arange(i, i + ww); wid[d:d + ww] = f
    memo = {}

    def word(f):
        if f in memo:
            return memo[f]
        out = []
        g = f
        while g >= 0:
            out.append(int(nb[g])); g = int(npar[g])
        wb = bytes(out[::-1]); memo[f] = wb
        return wb

    parts = []
    x = xr_p
    for _ in range(V):
        parts.append(word(int(wid[x]))); x = int(nxt[x])
    return x == xr_p and b"".join(parts) == b.T.tobytes()


if __name__ == "__main__":
    import frontier as FR
    sset, spec = sys.argv[1], sys.argv[2]
    for i in map(int, sys.argv[3:]):
        assert (i < 117) if sset == "x1" else (i % 50 == 0)
        b = B.load(i, sset)
        c = FR.Ctx(b)
        X = FR.mask_for(c, spec)
        st, ln, by = b.runs()
        pr_ = int(np.searchsorted(st, b.p, side="right") - 1)
        if not X[st[pr_]:st[pr_] + ln[pr_]].all():
            X[b.p] = False                                      # p is added back by the constructor itself
        xrun = X[st]
        assert np.array_equal(np.repeat(xrun, ln), X), "family must be a union of whole L runs"
        cnt, res = build(b, xrun)
        Xp = X.copy(); Xp[b.p] = True
        xr_p = int(np.count_nonzero(Xp[:b.p]))                   # X rows before p (p itself is in X)
        ref = FR.census(c, X, want_bwd=False)
        cnt.update(id=i, sset=sset, fam=spec, exact=bool(check(b, res, xr_p)), r=len(st),
                   census_E_fwd=ref["E_fwd"], census_nodes=ref["nodes_fwd"], census_V=ref["V"],
                   census_p_self=ref["p_self"], census_D=ref["D"])
        print(json.dumps(cnt), flush=True)
