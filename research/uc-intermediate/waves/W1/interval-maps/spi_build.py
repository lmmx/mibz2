"""Separator-parse inversion (SPI) constructor, run-only and exact: a witness for the W1 interval-maps body.

Input per block: the maximal L runs (start, length, byte) and the primary row p, i.e. exactly what Open's front
has.  Nothing from T, sa or lcp is used to BUILD; T is read only at the end to CHECK the result byte for byte.

Retained set X = {x : L[x] in SEP} u {p}.  The first-return map Psi_X (x -> next X row along the tour, with its
return word) is built by breadth-first backward induction:

  depth 1   for each c in SEP the F-bucket [C[c], C[c] + cnt[c]) (rows whose psi is a c-row), split into origin
            pieces where the X-rank of the corresponding c-row stops increasing by one (= the pieces of Q', i.e.
            runs of L restricted to X); plus the single row LF(p) if L[p] is not a separator
  step      every piece (row interval, origin X-rank, fragment id) is cut at L-run boundaries (and at p):
              cell in a separator run (or the row p)  -> FINAL piece of Psi_X: domain = X-ranks of the cell's
                                                         rows, image = origin X-ranks, word = fragment's word
              cell in a run of byte b not in SEP      -> mapped by ONE LF translation into the child fragment
                                                         (fragment, b); word(child) = b + word(fragment)
  end       no pieces left (every row of the block is visited exactly once, by LF bijectivity)

The final pieces are merged into maximal pieces (same word, consecutive domain and image) and the tour is walked
from p, spelling words, to check T exactly.  Counts printed: fragments, piece-cells (the constructor's interval
events), chain fragments, final pieces (raw / maximal), distinct words, word bytes, depth.

usage: python3 spi_build.py SSET SEPCHARS ID [ID ...]
"""
from __future__ import annotations

import json
import sys

import numpy as np

sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B  # noqa: E402


MERGE = True     # coalesce adjacent pieces of one fragment whose rows and origins both continue (+1)


def coalesce(S, E, O, Fd):
    """Pieces sorted by S: merge piece i into i-1 when same fragment, rows adjacent and origin continues."""
    if not MERGE or len(S) < 2:
        return S, E, O, Fd
    cont = np.zeros(len(S), bool)
    cont[1:] = (Fd[1:] == Fd[:-1]) & (E[:-1] == S[1:]) & (O[:-1] + (E[:-1] - S[:-1]) == O[1:])
    head = ~cont
    gid = np.cumsum(head) - 1
    last = np.r_[np.flatnonzero(head)[1:] - 1, len(S) - 1]
    return S[head], E[last], O[head], Fd[head]


def coalesce_j(S, E, O, Fd, J):
    """coalesce() that also carries the jump flag (a merged piece is a jump only if all its parts are)."""
    if not MERGE or len(S) < 2:
        return S, E, O, Fd, J
    cont = np.zeros(len(S), bool)
    cont[1:] = (Fd[1:] == Fd[:-1]) & (E[:-1] == S[1:]) & (O[:-1] + (E[:-1] - S[:-1]) == O[1:])
    head = ~cont
    last = np.r_[np.flatnonzero(head)[1:] - 1, len(S) - 1]
    gid = np.cumsum(head) - 1
    Jm = np.bincount(gid, weights=~J, minlength=int(head.sum())) == 0
    return S[head], E[last], O[head], Fd[head], Jm


def build(b, seps):
    n, p, L = b.n, b.p, b.L
    st, ln, by = b.runs()                      # from L only (the front's runs)
    nr = len(st)
    cnt = np.bincount(L, minlength=256).astype(np.int64)
    C = np.concatenate(([0], np.cumsum(cnt)))[:256]
    # occ_before per run (rank of the run's byte at its start), LF start of each run
    occ = np.zeros(nr, np.int64)
    run_cum = np.zeros(256, np.int64)
    # vectorised per-byte prefix sums over runs
    order = np.lexsort((np.arange(nr), by))
    lens_sorted = ln[order].astype(np.int64)
    by_sorted = by[order]
    cs = np.cumsum(lens_sorted) - lens_sorted
    first = np.searchsorted(by_sorted, np.arange(256))
    base = np.zeros(256, np.int64)
    base[by_sorted[first[first < nr]]] = cs[first[first < nr]]
    occ[order] = cs - base[by_sorted]
    lfst = C[by].astype(np.int64) + occ
    issep = np.zeros(256, bool); issep[list(seps)] = True
    sep_run = issep[by]
    # X-rank: X rows = rows of separator runs, plus p
    pr = int(np.searchsorted(st, p, side="right") - 1)
    xb = np.cumsum(np.where(sep_run, ln, 0)) - np.where(sep_run, ln, 0)   # X rows before each run (without p)
    p_extra = not sep_run[pr]

    def xrank(rows, ri):
        # X rows inside a separator run are its every row; inside a non-separator run only p (handled below)
        r = xb[ri] + np.where(sep_run[ri], rows - st[ri], 0)
        if p_extra:
            r = r + (rows > p)
        return r

    # run-level jump flag (instrumentation for a fast-forward bound): run j is "single" when its whole LF image lies
    # inside one L run (so every sub-interval of j maps without a cut) and neither j nor its image holds p
    kimg = np.searchsorted(st, lfst, side="right") - 1
    single = (lfst + ln <= st[kimg] + ln[kimg])
    if p_extra:
        single &= ~((lfst <= p) & (p < lfst + ln))
        single[pr] = False
    xr_p = int(xb[pr] + (0 if not sep_run[pr] else p - st[pr]))
    V = int(np.where(sep_run, ln, 0).sum()) + (1 if p_extra else 0)
    # ---- depth 1: origin pieces of each separator bucket (Q' pieces), and LF(p) ----
    s_l, e_l, o_l, f_l = [], [], [], []
    fbyte = []        # fragment -> its first byte (prepended)
    fpar = []         # fragment -> parent fragment (-1 at depth 1)
    fdep = []         # fragment -> word length (depth)
    for c in seps:
        rs = np.flatnonzero(by == c)          # c-runs in row order
        if len(rs) == 0:
            continue
        fid = len(fbyte); fbyte.append(c); fpar.append(-1); fdep.append(1)
        # k-th c-row <-> bucket row C[c] + k ; c-run j covers k in [occ, occ + len)
        k0 = occ[rs]; w = ln[rs].astype(np.int64)
        org = xrank(st[rs].astype(np.int64), rs)
        # split the c-run containing p (if p is not a separator but lies inside a c-run: impossible, L[p] = c)
        s_l.append(C[c] + k0); e_l.append(C[c] + k0 + w); o_l.append(org); f_l.append(np.full(len(rs), fid))
    if p_extra:
        fid = len(fbyte); fbyte.append(int(L[p])); fpar.append(-1); fdep.append(1)
        lp = int(lfst[pr] + (p - st[pr]))
        s_l.append(np.array([lp])); e_l.append(np.array([lp + 1])); o_l.append(np.array([xr_p])); f_l.append(np.array([fid]))
    S = np.concatenate(s_l); E = np.concatenate(e_l); O = np.concatenate(o_l); Fd = np.concatenate(f_l)
    o0 = np.argsort(S, kind="stable")
    S, E, O, Fd = coalesce(S[o0], E[o0], O[o0], Fd[o0])
    J = np.zeros(len(S), bool)
    jumped = 0
    d1_pieces = len(S)
    fin_dom, fin_img, fin_w, fin_f = [], [], [], []
    cells = 0
    depth = 0
    frag_cells = 0
    chain_frag = 0
    while len(S):
        depth += 1
        # cut every piece at run boundaries (iteratively) and at p
        outS, outE, outO, outF, outR, outJ = [], [], [], [], [], []
        while len(S):
            ri = np.searchsorted(st, S, side="right") - 1
            re = st[ri] + ln[ri]
            cut = np.minimum(E, re)
            # isolate p as its own cell when it is an extra X row
            if p_extra:
                hp = (S < p) & (cut > p) & (ri == pr)
                cut = np.where(hp, p, cut)
                hp2 = (S == p) & p_extra
                cut = np.where(hp2, p + 1, cut)
            outS.append(S); outE.append(cut); outO.append(O); outF.append(Fd); outR.append(ri); outJ.append(J)
            rest = cut < E
            S, E, O, Fd = cut[rest], E[rest], O[rest] + (cut[rest] - S[rest]), Fd[rest]
            J = np.zeros(int(rest.sum()), bool)
        S = np.concatenate(outS); E = np.concatenate(outE); O = np.concatenate(outO)
        Fd = np.concatenate(outF); R = np.concatenate(outR); J = np.concatenate(outJ)
        cells += len(S)
        jumped += int(J.sum())
        # per-fragment cell statistics (fragment ids at this depth)
        uf, inv, nc = np.unique(Fd, return_inverse=True, return_counts=True)
        final = sep_run[R] | (p_extra & (S == p))
        nfin = np.bincount(inv, weights=final, minlength=len(uf))
        uniq_rb = np.unique(inv * 256 + by[R])          # (fragment, byte) cells: the fragment-level cell count
        fc = np.bincount(uniq_rb // 256, minlength=len(uf))
        frag_cells += int(fc.sum())
        chain_frag += int(((nc == 1) & (nfin == 0)).sum())
        # finals
        if final.any():
            fs = S[final]; fr = R[final]
            fin_dom.append(xrank(fs, fr)); fin_img.append(O[final]); fin_w.append(E[final] - fs); fin_f.append(Fd[final])
        go = ~final
        S, E, O, Fd, R = S[go], E[go], O[go], Fd[go], R[go]
        Jn = single[R]
        if not len(S):
            break
        # child fragments: one per (fragment, byte)
        key = Fd * 256 + by[R].astype(np.int64)
        uk, kinv = np.unique(key, return_inverse=True)
        base_id = len(fbyte)
        fbyte.extend((uk % 256).tolist()); fpar.extend((uk // 256).tolist())
        fdep.extend((np.asarray(fdep)[uk // 256] + 1).tolist())
        newF = base_id + kinv
        S2 = lfst[R] + (S - st[R])
        E2 = S2 + (E - S)
        order = np.argsort(S2, kind="stable")
        S, E, O, Fd, J = coalesce_j(S2[order], E2[order], O[order], newF[order], Jn[order])
    dom = np.concatenate(fin_dom); img = np.concatenate(fin_img); w = np.concatenate(fin_w); fw = np.concatenate(fin_f)
    o = np.argsort(dom)
    dom, img, w, fw = dom[o], img[o], w[o], fw[o]
    assert dom[0] == 0 and np.all(dom[1:] == dom[:-1] + w[:-1]) and dom[-1] + w[-1] == V, "domain must tile X"
    raw = len(dom)
    # maximal pieces: same fragment (word) and consecutive image
    mer = np.ones(raw, bool)
    mer[1:] = ~((fw[1:] == fw[:-1]) & (img[1:] == img[:-1] + w[:-1]))
    maximal = int(mer.sum())
    nfrag = len(fbyte)
    wl = np.asarray(fdep)[fw]                       # word length of every raw piece
    cls = np.digitize(wl, [17, 33, 65])             # 0: <=16, 1: 17-32, 2: 33-64, 3: > 64
    vis = np.bincount(cls, weights=w, minlength=4).astype(np.int64)
    byt = np.bincount(cls, weights=w * wl, minlength=4).astype(np.int64)
    uw = np.unique(fw)
    lam = int(np.asarray(fdep)[uw].sum())
    return dict(merge=MERGE, d1_pieces=d1_pieces, runs_single=int(single.sum()), cells_jumped=jumped, V=V, vis_le16=int(vis[0]), vis_le32=int(vis[1]), vis_le64=int(vis[2]), vis_gt64=int(vis[3]),
                bytes_gt64=int(byt[3]), out_bytes=int(byt.sum()), Lam_trie=lam, nfrag=nfrag, cells=cells, frag_cells=frag_cells, chain_frag=chain_frag, depth=depth,
                raw_pieces=raw, max_pieces=maximal, words=len(np.unique(fw))), (dom, img, w, fw, np.array(fbyte), np.array(fpar), xr_p)


def word_bytes(f, fbyte, fpar, memo):
    if f in memo:
        return memo[f]
    out = []
    g = f
    while g >= 0:
        if g in memo:
            out.append(memo[g]); break
        out.append(bytes([int(fbyte[g])]))
        g = int(fpar[g])
    wb = b"".join(out)
    memo[f] = wb
    return wb


def check(b, res):
    dom, img, w, fw, fbyte, fpar, xr_p = res
    V = int(dom[-1] + w[-1])
    nxt = np.empty(V, np.int64); wid = np.empty(V, np.int64)
    for d, i, ww, f in zip(dom.tolist(), img.tolist(), w.tolist(), fw.tolist()):
        nxt[d:d + ww] = np.arange(i, i + ww); wid[d:d + ww] = f
    memo = {}
    parts = []
    x = xr_p
    for _ in range(V):
        parts.append(word_bytes(int(wid[x]), fbyte, fpar, memo))
        x = int(nxt[x])
    assert x == xr_p, "tour must close after V visits"
    out = b"".join(parts)
    return out == b.T.tobytes(), sum(len(v) for k, v in memo.items() if k in set(fw.tolist()))


if __name__ == "__main__":
    if sys.argv[1] == "--nomerge":
        MERGE = False
        sys.argv.pop(1)
    sset, sepchars = sys.argv[1], sys.argv[2]
    seps = [ord(c) for c in sepchars]
    for i in map(int, sys.argv[3:]):
        b = B.load(i, sset)
        cnt, res = build(b, seps)
        ok, lam = check(b, res)
        cnt.update(id=i, sset=sset, seps=sepchars, exact=bool(ok), Lam=int(lam), r=len(b.runs()[0]))
        print(json.dumps(cnt), flush=True)
