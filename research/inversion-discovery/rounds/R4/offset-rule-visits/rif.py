"""R4 offset-rule-visits, part 2: rigid-image fusion (RIF), the strongest bookkeeping-free band/offset skip rule.

Rule (uses only what Open's wiring has: links[a] = code(a) | succ(a), and word equality of codes/slots):
  pair (a, a+1) is FUSABLE iff succ(a+1) = succ(a) + 1, W(a) = W(a+1) and W(succ a) = W(succ a + 1)
  (rigid co-travel of the pair for one return, and equal words at both steps = a piece of the 2-step labelled map).
  unit = maximal D-run of fusable pairs (width w = pairs + 1).  F = rows of units with w >= Wmin.
  Y = succ(F) minus the mark D(p).  R* = R \\ Y.  Tower law (FirstReturn.firstReturn_subset_one): every row of
  R* now returns to the first R*-row on its R-path, with the concatenated word; chains compose.
  The chase is Open's (one link load per R*-visit); only links of fused rows and the dictionary change.
Counts (oracle layout of the tour, for counting only): removed visits |Y|, fused rows, composite code groups
(maximal D-runs of fused rows with equal new word), composite bytes, chain events, word-class changes, reuse
distance of the removed visits (link line touched within the previous 4096 visits).  Byte-exact replay of the
R* walk from p built only from (succ, words) of R.

usage: python3 rif.py ID [ID ...]  -> one JSON line per block
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/offset-rule-visits")
import common as C  # noqa: E402

B = C.B
WMINS = (1, 2, 3, 4, 6, 8, 12, 16)


def classes(ell):
    return dict(lit=int((ell == 1).sum()), inl=int(((ell >= 2) & (ell <= 16)).sum()), long=int((ell > 16).sum()))


def runs_of_true(x):
    """start, length of maximal runs of True in bool array x"""
    d = np.diff(np.concatenate(([0], x.astype(np.int8), [0])))
    s = np.flatnonzero(d == 1)
    e = np.flatnonzero(d == -1)
    return s, e - s


def reuse_gap(lines):
    """for each position j of the sequence, j - (previous position with the same line), inf if none"""
    n = len(lines)
    o = np.lexsort((np.arange(n), lines))
    ls = lines[o]
    g = np.full(n, np.iinfo(np.int64).max // 4, np.int64)
    same = ls[1:] == ls[:-1]
    gg = np.diff(o)
    gs = np.full(n, np.iinfo(np.int64).max // 4, np.int64)
    gs[1:][same] = gg[same]
    g[o] = gs
    return g


def analyse(i, replay=True):
    t0 = time.time()
    b = B.load(i)
    Tr = C.Tour(b)
    m, succ, ell, dp = Tr.m, Tr.succ, Tr.ell, Tr.dp
    lc = Tr.lcp_adj()
    eqw = (ell[:-1] == ell[1:]) & (lc >= ell[:-1])               # W(a) == W(a+1)
    tw = (succ[1:] == succ[:-1] + 1) & eqw                         # twin pair (a, a+1)
    sa_ = np.minimum(succ[:-1], m - 2)
    f2 = tw & (succ[:-1] < m - 1) & eqw[sa_]                       # fusable pair
    us, ul = runs_of_true(f2)                                       # unit = pairs us..us+ul-1 -> rows us..us+ul
    uw = ul + 1
    rec = dict(id=i, n=b.n, m=m, twins=int(tw.sum()), P1=int(m - tw.sum()), fusable_pairs=int(f2.sum()),
               units=len(us), unit_rows=int(uw.sum()), unit_width=C.qstats(uw), base=classes(ell))
    lines_all = Tr.trk // 16                                        # link line (16 x 4 B) of each visit
    gap_all = reuse_gap(lines_all)
    rec["near4096_all"] = round(float((gap_all <= 4096).mean()), 4)
    lcp = b.lcp.astype(np.int64)
    R = Tr.rows
    res = {}
    for wmin in WMINS:
        sel = uw >= wmin
        if wmin == 1:                                               # every row fuses with its successor (pairing)
            Fmask = np.ones(m, bool)
        else:
            Fmask = np.zeros(m, bool)
            st = us[sel]
            ln = uw[sel]
            idx = np.repeat(st, ln) + (np.arange(ln.sum()) - np.repeat(np.cumsum(ln) - ln, ln))
            Fmask[idx] = True
        Ymask = np.zeros(m, bool)
        Ymask[succ[Fmask]] = True
        Ymask[dp] = False
        if wmin == 1:                                              # pairing: remove every other visit in tour order
            Ymask[:] = False
            Ymask[Tr.trk[1::2]] = True
            Ymask[dp] = False
        keep_t = ~Ymask[Tr.trk]                                     # tour order
        kt = np.flatnonzero(keep_t)
        V = len(kt)
        tk = Tr.t[Tr.trk[kt]]
        ell_s = np.diff(np.append(tk, b.n))                         # new word lengths, tour order of kept visits
        merged = np.diff(np.append(kt, m))                          # R-visits merged into each kept visit
        a_k = Tr.trk[kt]                                            # D-rank of kept visits
        fused = merged > 1
        r = dict(V=V, removed=int(m - V), removed_per_m=round((m - V) / m, 4), fused_rows=int(fused.sum()),
                 after=classes(ell_s), merged_max=int(merged.max()),
                 merged_hist={str(k): int((merged == k).sum()) for k in (2, 3, 4, 5, 8)})
        # composite code groups: maximal D-runs of fused rows with equal new word
        ellD = np.zeros(m, np.int64)
        ellD[a_k] = ell_s
        fusD = np.zeros(m, bool)
        fusD[a_k[fused]] = True
        mergedD = np.zeros(m, np.int64)
        mergedD[a_k] = merged
        same = fusD[:-1] & fusD[1:] & (ellD[:-1] == ellD[1:]) & (lc >= ellD[:-1])
        ngroups = int(fusD.sum() - same.sum())
        first = fusD.copy()
        first[1:] &= ~same
        gl = ellD[first]
        r["code_groups"] = ngroups
        r["code_groups_inline"] = int((gl <= 16).sum())
        r["code_groups_long"] = int((gl > 16).sum())
        r["composite_bytes_long"] = int(gl[gl > 16].sum())
        r["composite_bytes_inline"] = int(gl[gl <= 16].sum())
        r["chain_events"] = int((mergedD[first] - 1).sum())
        r["rows_per_group"] = round(float(fusD.sum() / max(ngroups, 1)), 3)
        # reuse distance of the removed visits (their link line touched within the previous 4096 visits)
        rem_t = np.flatnonzero(~keep_t)
        r["removed_near4096"] = round(float((gap_all[rem_t] <= 4096).mean()), 4) if len(rem_t) else None
        # distinct composite words by content (dictionary dedup potential)
        if replay and wmin in (2, 4, 8):
            H = C.Hasher(b.T)
            tf = Tr.t[a_k[fused]]
            hk = H.seg(tf, ell_s[fused])
            r["distinct_composite_words"] = int(len(np.unique(np.stack([hk, ell_s[fused]], 1), axis=0)))
            # byte-exact replay: walk R* from the mark with next* built from succ only (follow succ through Y)
            nxt = succ.copy()
            for _ in range(int(merged.max()) + 1):
                hit = Ymask[nxt]
                if not hit.any():
                    break
                nxt[hit] = succ[nxt[hit]]
            keepD = ~Ymask
            a = dp
            out = np.empty(b.n, np.uint8)
            pos = 0
            T = b.T
            tD = Tr.t
            steps = 0
            seen = 0
            # composite word of a kept row = concatenation of R-words along succ until the next kept row
            while True:
                x = a
                while True:
                    l = int(ell[x])
                    out[pos:pos + l] = T[tD[x]:tD[x] + l]
                    pos += l
                    x = int(succ[x])
                    if keepD[x]:
                        break
                steps += 1
                assert x == nxt[a]
                a = x
                if a == dp:
                    break
                seen += 1
                if steps > m:
                    raise RuntimeError("no cycle")
            r["replay_exact"] = bool(pos == b.n and steps == V and (out == T).all())
        res[str(wmin)] = r
    rec["fusion"] = res
    rec["secs"] = round(time.time() - t0, 1)
    return rec


if __name__ == "__main__":
    for i in map(int, sys.argv[1:]):
        print(json.dumps(analyse(i)), flush=True)
