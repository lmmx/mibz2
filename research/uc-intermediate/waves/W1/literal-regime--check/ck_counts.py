"""Independent checker recount for W1 literal-regime B2 (chain-free descending sweep) and B1 (walk-parity
in-place sweep). Written from MODEL/map definitions, not from the inventor's scripts.

Model of Open's link map built from the captures (analysis only):
  retained rows S = maximal L runs of width <= 16, plus p (blocks.open_retained);
  D(x) = retained rank of row x in row order; m = |S|; root = D(p);
  tour order = S sorted by sa; psi_R(x) = next retained row in tour order; word(x) = T[t, t+len);
  literal x: len == 1, code = F[x] = T[t] (< 256); non-literal: code >= 256.
  ret_start[a] = #retained rows with F < a (row order is F order, so byte a's bucket is a D-interval).
  anchors at[i] = (root + i*m//96) % m carry sentinels (code stop >= 256) during the sweep.
B2 (desc): bytes a = 255..0; x literal non-anchor in bucket a; candidate iff D(y) >= ret_start[a+1];
  compose iff y literal, non-anchor, not yet composed. Touched rows = the descending suffix scan from the top of
  the bucket down to (and including) the first plain-literal row whose y < ret_start[a+1] (anchors read as
  non-literal and are passed).
B1 (parity): x in increasing D over all literal non-anchor x: gather y; compose iff y literal non-anchor and y
  not yet composed (composed only when D(y) < D(x)).
Dead = rows skipped by the composed walk (explicit walk from root). Pairs = distinct (a, b); runs = maximal runs
of equal b among composites in sweep order.
Usage: python3 ck_counts.py SSET ID [ID ...]   (one JSON line per block)
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
import blocks as B  # noqa: E402

NA = 96


def model(b):
    mask = b.open_retained()
    srt = np.flatnonzero(mask)              # retained rows in row (D) order
    m = len(srt)
    D = np.full(b.n, -1, np.int64)
    D[srt] = np.arange(m)
    rows, t, lens = b.tour(mask)            # tour order
    dr = D[rows]                            # D of tour position k
    nxtD = np.empty(m, np.int64)            # psi_R in D space
    nxtD[dr] = np.roll(dr, -1)
    wl = np.empty(m, np.int64)
    wl[dr] = lens
    tt = np.empty(m, np.int64)
    tt[dr] = t
    T = b.T
    Fb = T[tt].astype(np.int64)             # F byte of each retained row (first byte of its word)
    root = int(D[b.p])
    cnt = np.bincount(Fb, minlength=256)
    rs = np.concatenate(([0], np.cumsum(cnt))).astype(np.int64)   # ret_start[0..256]
    st, ln, _ = b.runs()
    wown = np.repeat(ln, ln)[srt]           # own L-run width of each retained row
    return m, nxtD, wl, tt, Fb, root, rs, wown, dr


def anchors(m, root):
    at = np.array([(root + i * m // NA) % m for i in range(NA)], np.int64)
    tag = np.zeros(m, bool)
    tag[at] = True
    return at, tag


def sweep_desc(m, nxtD, wl, Fb, rs, tag):
    lit = (wl == 1) & ~tag                  # plain literal link, not a sentinel
    comp = np.zeros(m, bool)
    cand_total = 0
    touched = 0
    order_b = []                            # composite b in sweep order (for runs)
    pairs = 0
    runs = 0
    trans = 0
    for a in range(255, -1, -1):
        lo, hi = rs[a], rs[a + 1]
        if hi <= lo:
            continue
        xs = np.arange(lo, hi)
        ly = lit[xs]
        y = nxtD[xs]
        cnd = ly & (y >= hi)
        # suffix property: among plain-literal rows, candidates are a suffix in D order
        litpos = np.flatnonzero(ly)
        if len(litpos):
            c_of_lit = cnd[litpos]
            # first non-candidate literal scanning downward = last literal row that is not a candidate
            noncand = np.flatnonzero(~c_of_lit)
            if len(noncand):
                stop_at = litpos[noncand[-1]]
                assert c_of_lit[noncand[-1] + 1:].all() if noncand[-1] + 1 < len(c_of_lit) else True
                assert not c_of_lit[:noncand[-1] + 1].any(), "suffix property violated"
                touched += (hi - lo) - stop_at
                scan = slice(stop_at, hi - lo)
            else:
                touched += hi - lo
                scan = slice(0, hi - lo)
            sl = ly[scan]
            trans += int(np.count_nonzero(sl[1:] != sl[:-1]))
        else:
            touched += hi - lo
        cx = xs[cnd]
        cand_total += len(cx)
        cy = nxtD[cx]
        ok = lit[cy] & ~comp[cy]
        comp[cx[ok]] = True
        bb = Fb[cy[ok]][::-1]               # descending scan order
        if len(bb):
            runs += 1 + int(np.count_nonzero(bb[1:] != bb[:-1]))
            pairs += len(np.unique(bb))
    return comp, cand_total, touched, pairs, runs, trans


def sweep_parity(m, nxtD, wl, Fb, rs, tag):
    lit = ((wl == 1) & ~tag).tolist()
    nx = nxtD.tolist()
    comp = [False] * m
    cand = 0
    for x in range(m):
        if not lit[x]:
            continue
        cand += 1
        y = nx[x]
        if lit[y] and not comp[y]:
            comp[x] = True
    comp = np.array(comp, bool)
    a = Fb[np.flatnonzero(comp)]
    bb = Fb[nxtD[np.flatnonzero(comp)]]
    pairs = len(set(zip(a.tolist(), bb.tolist())))
    return comp, cand, pairs


def walk(m, nxtD, comp, root):
    """explicit walk from root over the composed map; returns (visits, covered, skipped mask)"""
    nx = nxtD.tolist()
    cp = comp.tolist()
    skipped = np.zeros(m, bool)
    vis = 0
    cov = 0
    x = root
    sk = []
    while True:
        vis += 1
        if cp[x]:
            y = nx[x]
            sk.append(y)
            cov += 2
            x = nx[y]
        else:
            cov += 1
            x = nx[x]
        if x == root or vis > m + 1:
            break
    skipped[sk] = True
    return vis, cov, skipped


def one(sset, i):
    b = B.load(i, sset)
    m, nxtD, wl, tt, Fb, root, rs, wown, dr = model(b)
    at, tag = anchors(m, root)
    out = {"id": i, "m": m, "lit": int((wl == 1).sum())}
    comp, cand, touched, pairs, runs, trans = sweep_desc(m, nxtD, wl, Fb, rs, tag)
    vis, cov, sk = walk(m, nxtD, comp, root)
    J = int(comp.sum())
    out.update(desc_cand=cand, desc_J=J, desc_dead=m - vis, desc_cov=cov, desc_touched=int(touched),
               desc_pairs=pairs, desc_runs=runs, desc_trans=trans,
               desc_bytes=int(np.count_nonzero(rs[1:] > rs[:-1])),
               desc_wasted=int((comp & sk).sum()),
               desc_dead_w1=int((sk & (wown == 1)).sum()))
    comp1, cand1, pairs1 = sweep_parity(m, nxtD, wl, Fb, rs, tag)
    vis1, cov1, sk1 = walk(m, nxtD, comp1, root)
    out.update(par_cand=cand1, par_J=int(comp1.sum()), par_dead=m - vis1, par_cov=cov1, par_pairs=pairs1)
    return out


if __name__ == "__main__":
    sset = sys.argv[1]
    for i in map(int, sys.argv[2:]):
        print(json.dumps(one(sset, i)), flush=True)
