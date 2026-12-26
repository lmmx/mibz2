"""Checker counts for B3 (byte-ordered greedy literal pairs), independent of the inventor's q*.py.

Rank-space implementation (inventor works in text order). Per block, E0 on captures (oracle-derived, analysis only):

  m, bits, stop, ns          retained rows (own run computation), link bits, code cap, thick strips
  lit, lit_s64               literal rows (return time 1); literal rows whose byte is in S64
  hist                       literal-row byte histogram (to re-derive S64 on TRAIN)
  P                          greedy |P|, natural decreasing order, exact availability (oracle), v not an anchor
  jw                         J-chase visits (96 anchors, 12-lane semantics not needed): asserted == m - P, one cycle
  cand                       compare-form candidates: literal S64 u with F[v] > F[u] (the inventor's gathers)
  cand_lit                   ... of which v is literal (the gathers a literal-row certificate allows)
  unwritten                  candidates whose edges[v] is NOT yet written when u is wired in the single-pass
                             decreasing-byte spec (v non-literal and its pass byte L[next v] < a, or == a with
                             next(v) > v): the slot holds whatever the buffer held before (arena/strip/image words,
                             the long-dedup table, or a previous block's links)
  unwritten_lo               ... of which v < 17*ns + 12 (construction scratch region, content unknown here)
  stale_*                    previous-block model (worker's previous block = TRAIN block id-1): slots >= 17ns+12 and
                             < m_prev hold its links; decoded with this block's bits: false patches (code in S64),
                             targets >= m (out-of-bounds chase load), chase outcome (refused / accepted-wrong)
  aa_conf_bands, aa_conf_rows, aa_end_rows
                             maximal literal bands of byte a containing both a row with next in J(a,1) and a
                             patched row; patched rows inside them; such bands whose first or last row is patched
                             (the AaBand read-back reads a patched target)
  alias_cmp2, alias_cmp3     binary-search probes of edited_length (J(a,2), J(a,3)) that land on an unpatched
                             literal anchor carrying the inventor's literal-alias code (>= 256, length 1):
                             cmp2_single_hop indexes w[1] of a 1-byte word (panic), cmp3 reads slot byte 2 (garbage)
  pairs                      distinct (a, c) pair codes used
  base_codes                 256 + short non-literal maximal bands + distinct LONG words (code-space estimate)
  l2<var>_*                  LRU replay (var = base: the shipped single increasing pass without gathers) of the wiring access stream (64 B lines; 256 KiB 4-way 1024 sets, and fully
                             associative), two variants: 'tp' two-phase (non-literal and non-S64 bands first in
                             shipped order, then S64 literal bands in decreasing byte order, gathering edges[v] for
                             every candidate v with F[v] > a) and 'sp' single pass with a literal bitset; counts gather line
                             accesses and their L2 misses, store and queue line accesses
Usage: python3 c1.py ID [ID...]   (env SSET=x1|distinct, LRU=0 to skip the replay)
"""
import json
import os
import sys
from collections import OrderedDict

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = HERE.rsplit("/waves/", 1)[0]
sys.path.insert(0, ROOT + "/tools")
import blocks as B  # noqa: E402

SSET = os.environ.get("SSET", "x1")
DO_LRU = os.environ.get("LRU", "1") == "1"
S64 = json.load(open(os.path.join(HERE, "s64_check.json")))["S64"]
NANCH = 96


def structure(b):
    L = b.L
    n = b.n
    head = np.ones(n, bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    keep = np.repeat(ln <= 16, ln)
    keep[b.p] = True
    ns = int((ln > 16).sum())
    # primary inside a strip splits it: [from,p) and (p,end) both stay thick when non-empty
    k = np.searchsorted(st, b.p, side="right") - 1
    if ln[k] > 16 and b.p > st[k] and b.p < st[k] + ln[k] - 1:
        ns += 1
    R = np.flatnonzero(keep)                       # retained rows, row order = rank order
    m = len(R)
    sa = b.sa
    tR = sa[R]
    o = np.argsort(tR, kind="stable")              # visit order
    tau = tR[o]
    assert tau[0] == 0 and R[o[0]] == b.p
    wl_t = np.diff(np.append(tau, n))
    nr = np.empty(m, np.int64)
    nr[o] = np.roll(o, -1)                         # rank -> next rank
    wl = np.empty(m, np.int64)
    wl[o] = wl_t
    T = b.T
    fb = T[tR].astype(np.int64)                    # first byte of the word = F byte of the row
    assert (np.diff(fb) >= 0).all()                # retained ranks are F-sorted
    pb = L[R[nr]].astype(np.int64)                 # pass byte = L of the next row = last byte of the word
    assert (pb == T[(tR[nr] - 1) % n]).all()
    root = int(np.flatnonzero(R == b.p)[0])
    return dict(n=n, m=m, ns=ns, R=R, tR=tR, nr=nr, wl=wl, fb=fb, pb=pb, root=root, T=T, o=o)


def greedy(s, inS, anchor):
    m, nr, wl, fb = s["m"], s["nr"], s["wl"], s["fb"]
    lit = wl == 1
    patched = np.zeros(m, bool)
    for a in range(255, -1, -1):
        if not inS[a]:
            continue
        U = np.flatnonzero(lit & (fb == a))
        if not len(U):
            continue
        V = nr[U]
        el = lit[V] & inS[fb[V]] & (fb[V] > a) & ~anchor[V] & ~patched[V]
        patched[U[el]] = True
    return patched


def chase(m, root, J, anchor_list, aid, pairflag=None):
    """96-segment chase semantics: walk from each anchor to the next anchor; returns (taken, ok, why[, pairs])."""
    taken = 0
    pairs = 0
    follower = np.full(NANCH, -1, np.int64)
    Jl = J.tolist()
    pf = pairflag.tolist() if pairflag is not None else None
    for i, a in enumerate(anchor_list):
        x = a
        while True:
            taken += 1
            if pf is not None:
                pairs += pf[x]
            if taken > m:
                return taken, False, "taken>m"
            x = Jl[x]
            if x < 0 or x >= m:
                return taken, False, "oob"
            if aid[x] >= 0:
                follower[i] = aid[x]
                break
    seen = np.zeros(NANCH, bool)
    sgm = 0
    for _ in range(NANCH):
        if seen[sgm]:
            return taken, False, "cycle"
        seen[sgm] = True
        sgm = follower[sgm]
    if sgm != 0 or not seen.all():
        return taken, False, "cycle"
    if pf is not None:
        return taken, True, "ok", pairs
    return taken, True, "ok"


def bsearch_probes(lo, hi, key):
    """probes of the two shipped binary searches (lower bound of key>=0, then of key>0 from there)."""
    probes = []
    l, h = lo, hi
    while l < h:
        mid = (l + h) >> 1
        probes.append(mid)
        if key(mid) < 0:
            l = mid + 1
        else:
            h = mid
    lo2 = l
    h = hi
    while l < h:
        mid = (l + h) >> 1
        probes.append(mid)
        if key(mid) <= 0:
            l = mid + 1
        else:
            h = mid
    return lo2, l, probes


class LRU:
    def __init__(self, ways=4, sets=1024):
        self.ways, self.sets = ways, sets
        self.s = [[] for _ in range(sets)]
        self.fa = OrderedDict()
        self.cap = ways * sets

    def access(self, line):
        """returns (miss_setassoc, miss_fullyassoc)"""
        st = self.s[line & (self.sets - 1)]
        if line in st:
            st.remove(line)
            st.insert(0, line)
            ms = False
        else:
            st.insert(0, line)
            if len(st) > self.ways:
                st.pop()
            ms = True
        fa = self.fa
        if line in fa:
            fa.move_to_end(line)
            mf = False
        else:
            fa[line] = None
            if len(fa) > self.cap:
                fa.popitem(last=False)
            mf = True
        return ms, mf


def lru_replay(s, inS, patched, variant):
    """Replay the wiring access stream. Lines: edges at line x>>4; queues at QOFF + chunked u16 layout."""
    m, nr, wl, fb, pb = s["m"], s["nr"], s["wl"], s["fb"], s["pb"]
    lit = wl == 1
    pred = np.empty(m, np.int64)
    pred[nr] = np.arange(m)
    # queue a = targets y with pass byte of pred(y) == a, i.e. L[R[y]] == a, in increasing y
    Ly = pb[pred]
    qorder = np.lexsort((np.arange(m), Ly))        # by byte, then y
    qbyte = Ly[qorder]
    starts = np.searchsorted(qbyte, np.arange(257))
    # chunk layout: 1,008 ranks per 2 KiB chunk, chunks allocated per byte in byte order
    QOFF = 1 << 22
    chunk0 = np.zeros(257, np.int64)
    cnt = np.diff(starts)
    chunk0[1:] = np.cumsum((cnt + 1007) // 1008)
    qline = np.empty(m, np.int64)
    pos = np.arange(m) - starts[qbyte]
    qline[qorder] = QOFF + ((chunk0[qbyte] + pos // 1008) * 2048 + 2 * (pos % 1008)) // 64
    c = LRU()
    st = dict(g_acc=0, g_ms=0, g_mf=0, s_acc=0, s_ms=0, q_acc=0, q_ms=0, lanes=0)
    last = [None, None, None]

    def acc(kind, line):
        if last[kind] == line:
            return
        last[kind] = line
        ms, mf = c.access(line)
        if kind == 0:
            st["g_acc"] += 1
            st["g_ms"] += ms
            st["g_mf"] += mf
        elif kind == 1:
            st["s_acc"] += 1
            st["s_ms"] += ms
        else:
            st["q_acc"] += 1
            st["q_ms"] += ms

    def pass_rows(ys, gather_ok):
        # ys: targets in queue order for one byte; rows processed in 8-lane vectors
        xs = pred[ys]
        for k0 in range(0, len(ys), 8):
            yv = ys[k0:k0 + 8]
            xv = xs[k0:k0 + 8]
            for ln_ in np.unique(qline[yv]).tolist():
                acc(2, ln_)
            if gather_ok is not None:
                g = yv[gather_ok[k0:k0 + 8]]
                st["lanes"] += len(g)
                for ln_ in np.unique(g >> 4).tolist():
                    acc(0, ln_)
            for ln_ in np.unique(xv >> 4).tolist():
                acc(1, ln_)

    s64lit_src = lit & inS[fb]                      # u literal S64 (its pass byte = its F byte)
    for_order = range(256) if variant == "tp" else range(255, -1, -1)
    if variant == "base":                           # shipped wiring: increasing byte, one pass, no gathers
        for a in range(256):
            ys = qorder[starts[a]:starts[a + 1]]
            if len(ys):
                pass_rows(ys, None)
    elif variant == "tp":
        for a in for_order:                         # phase 1: everything except S64 literal sources
            ys = qorder[starts[a]:starts[a + 1]]
            sel = ~s64lit_src[pred[ys]]
            if sel.any():
                pass_rows(ys[sel], None)
        for a in range(255, -1, -1):                # phase 2: S64 literal sources, decreasing byte
            ys = qorder[starts[a]:starts[a + 1]]
            sel = s64lit_src[pred[ys]]
            if sel.any():
                y2 = ys[sel]
                g = fb[y2] > a                      # no literal certificate needed: every link is final here
                pass_rows(y2, g)
    else:
        for a in for_order:                         # single pass, decreasing byte, bitset-certified gathers
            ys = qorder[starts[a]:starts[a + 1]]
            u = pred[ys]
            g = s64lit_src[u] & lit[ys] & (fb[ys] > a)
            pass_rows(ys, g)
    return st


def lit_bands(s):
    """maximal literal bands per byte: consecutive literal ranks of one F byte whose targets are consecutive in the
    pass-byte queue. Returns band id per rank (-1 for non-literal)."""
    m, nr, wl, fb, pb = s["m"], s["nr"], s["wl"], s["fb"], s["pb"]
    lit = wl == 1
    pred = np.empty(m, np.int64)
    pred[nr] = np.arange(m)
    Ly = pb[pred]
    qorder = np.lexsort((np.arange(m), Ly))
    qpos = np.empty(m, np.int64)
    qpos[qorder] = np.arange(m)
    cont = np.zeros(m, bool)
    cont[1:] = lit[1:] & lit[:-1] & (fb[1:] == fb[:-1]) & (qpos[nr[1:]] == qpos[nr[:-1]] + 1)
    bid = np.cumsum(~cont) - 1
    bid[~lit] = -1
    return bid


def one(i, prev):
    b = B.load(i, SSET)
    s = structure(b)
    m, nr, wl, fb, pb, root, n, ns = s["m"], s["nr"], s["wl"], s["fb"], s["pb"], s["root"], s["n"], s["ns"]
    lit = wl == 1
    bits = max(1, int(np.ceil(np.log2(m))))
    stop = min((2 ** 32 - 1) >> bits, 65535)
    mask = (1 << bits) - 1
    inS = np.zeros(256, bool)
    inS[np.array(S64)] = True
    at = [(root + k * m // NANCH) % m for k in range(NANCH)]
    anchor = np.zeros(m, bool)
    anchor[at] = True
    aid = np.full(m, -1, np.int64)
    aid[at] = np.arange(NANCH)
    patched = greedy(s, inS, anchor)
    P = int(patched.sum())
    assert not (patched & patched[nr]).any()
    # J chase
    J = np.where(patched, nr[nr], nr)
    taken, ok, why = chase(m, root, J, at, aid)
    assert ok and taken == m - P, (i, taken, m - P, why)
    # spelled length check: J words sum to n
    jlen = int(wl.sum() + 0)
    assert jlen == n
    out = dict(id=i, n=n, m=m, ns=ns, bits=bits, stop=stop, lit=int(lit.sum()),
               lit_s64=int((lit & inS[fb]).sum()), P=P, jw=taken)
    out["hist"] = np.bincount(fb[lit], minlength=256).tolist()
    # candidates (compare form) and the unwritten-slot hazard of the single-pass spec
    U = np.flatnonzero(lit & inS[fb])
    a = fb[U]
    V = nr[U]
    candm = fb[V] > a
    Uc, Vc, ac = U[candm], V[candm], a[candm]
    out["cand"] = int(len(Uc))
    out["cand_lit"] = int(lit[Vc].sum())
    out["cand_nonanchor"] = int((~anchor[Vc]).sum())
    unw = ~lit[Vc] & ((pb[Vc] < ac) | ((pb[Vc] == ac) & (nr[Vc] > Vc)))
    out["unwritten"] = int(unw.sum())
    lo_region = 17 * ns + 12
    out["unwritten_lo"] = int((unw & (Vc < lo_region)).sum())
    # previous-block stale model
    if prev is not None and prev["m"] > 0:
        pm, pcode, pnr, pbits = prev["m"], prev["code"], prev["nr"], prev["bits"]
        e_prev = (pcode.astype(np.int64) << pbits) | pnr
        Vu, Uu, au = Vc[unw], Uc[unw], ac[unw]
        known = (Vu >= lo_region) & (Vu < pm)
        e = e_prev[np.where(known, Vu, 0)]
        cst = e >> bits
        tgt = e & mask
        fp = known & (cst < 256) & inS[np.minimum(cst, 255)]
        out["stale_known"] = int(known.sum())
        out["stale_false_patch"] = int(fp.sum())
        out["stale_oob"] = int((fp & (tgt >= m)).sum())
        # chase outcome with the false patches applied (in-range targets only; any oob is UB in the real kernel)
        if fp.any():
            J2 = J.copy()
            fpu = Uu[fp]
            J2[fpu] = tgt[fp]
            pflag = patched.copy()
            pflag[fpu] = True
            res = chase(m, root, J2, at, aid, pflag)
            if not res[1]:
                out["stale_chase"] = res[2]
            else:
                t2, pw = res[0], res[3]
                # inventor's check (taken + pairs == m) and the wiring-count check (taken == m - |P| incl. false)
                out["stale_chase"] = ("ACCEPTED-WRONG" if t2 + pw == m else "count-refused")
                out["stale_wiring_check"] = "ACCEPTED-WRONG" if t2 == m - int(pflag.sum()) else "count-refused"
            out["stale_taken"] = int(res[0])
        else:
            out["stale_chase"] = "none"
    # AaBand conflicts (maximal literal bands)
    bid = lit_bands(s)
    isaa = lit & (fb[nr] == fb)                     # literal row whose next starts with its own byte ('aa')
    lb = bid >= 0
    nb = int(bid.max()) + 1 if lb.any() else 0
    has_aa = np.bincount(bid[lb], weights=isaa[lb], minlength=nb) > 0
    has_p = np.bincount(bid[lb], weights=patched[lb], minlength=nb) > 0
    conf = has_aa & has_p
    out["lit_bands"] = int(len(np.unique(bid[lb])))
    out["aa_conf_bands"] = int(conf.sum())
    out["aa_conf_rows"] = int((patched & lb & conf[np.maximum(bid, 0)]).sum())
    first = np.zeros(m, bool)
    first[np.flatnonzero(lb)] = True
    firsts = np.flatnonzero(lb & (np.r_[True, bid[1:] != bid[:-1]]))
    lasts = np.flatnonzero(lb & (np.r_[bid[:-1] != bid[1:], True]))
    endp = np.zeros(nb, bool)
    endp[bid[firsts[patched[firsts]]]] = True
    endp[bid[lasts[patched[lasts]]]] = True
    out["aa_end_bands"] = int((conf & endp).sum())
    # alias-probe hazard in edited_length's single-hop searches
    tR, T = s["tR"], s["T"]
    alias = anchor & lit & ~patched
    rs = np.searchsorted(fb, np.arange(257))
    a2, a3, bytes_aa = 0, 0, 0
    for byte in range(256):
        lo1, hi1 = int(rs[byte]), int(rs[byte + 1])
        if lo1 >= hi1:
            continue
        # byte has AaBands iff some link of pass byte `byte` targets J(byte,1)
        x_aa = np.flatnonzero((pb == byte) & (fb[nr] == byte))
        if not len(x_aa):
            continue
        bytes_aa += 1
        sec = T[(tR + 1) % n].astype(np.int64)
        lo2, hi2, pr = bsearch_probes(lo1, hi1, lambda r: int(sec[r]) - byte)
        a2 += int(alias[pr].sum())
        if lo2 == hi2:
            continue
        y = nr[x_aa]
        if not ((y >= lo2) & (y < hi2)).any():
            continue
        thr = T[(tR + 2) % n].astype(np.int64)
        _, _, pr3 = bsearch_probes(lo2, hi2, lambda r: int(thr[r]) - byte)
        a3 += int(alias[pr3].sum())
    out["alias_cmp2"] = a2
    out["alias_cmp3"] = a3
    out["aa_bytes"] = bytes_aa
    # pairs and code space
    pu = np.flatnonzero(patched)
    out["pairs"] = int(len(np.unique(fb[pu] * 256 + fb[nr[pu]])))
    # maximal non-literal bands with words <= 16 B: consecutive ranks, consecutive targets, same word
    o = s["o"]
    h1 = np.zeros(m, np.uint64)
    TT = T.astype(np.uint64)
    # content hash of words via prefix sums of a polynomial-free mix (exact check below by length+bytes)
    wid = np.empty(m, np.int64)
    wid[:] = -1
    nonlit = np.flatnonzero(~lit)
    keys = {}
    tl = tR.tolist()
    wll = wl.tolist()
    Tb = T.tobytes() + T[:20000].tobytes()
    for r in nonlit.tolist():
        st_ = tl[r]
        k = Tb[st_:st_ + wll[r]]
        wid[r] = keys.setdefault(k, len(keys))
    short = ~lit & (wl <= 16)
    predq = np.empty(m, np.int64)
    predq[nr] = np.arange(m)
    qo = np.lexsort((np.arange(m), pb[predq]))
    qp = np.empty(m, np.int64)
    qp[qo] = np.arange(m)
    contn = np.zeros(m, bool)
    contn[1:] = short[1:] & short[:-1] & (wid[1:] == wid[:-1]) & (qp[nr[1:]] == qp[nr[:-1]] + 1)
    out["short_bands"] = int((short & ~contn).sum())
    longw = ~lit & (wl > 16)
    out["long_distinct"] = int(len(np.unique(wid[longw])))
    out["base_codes"] = 256 + out["short_bands"] + out["long_distinct"]
    if DO_LRU:
        for var in ("base", "tp", "sp"):
            r_ = lru_replay(s, inS, patched, var)
            for k, v in r_.items():
                out[f"l2{var}_{k}"] = int(v)
    # export this block's final links for the next block's stale model (B3 also ran there: pair codes >= 256)
    code = np.where(lit, fb, 257)
    code[patched] = 300
    return out, dict(m=m, code=code, nr=np.where(patched, nr[nr], nr), bits=bits)


def links_only(i):
    b = B.load(i, SSET)
    s = structure(b)
    m, nr, wl, fb, root = s["m"], s["nr"], s["wl"], s["fb"], s["root"]
    lit = wl == 1
    bits = max(1, int(np.ceil(np.log2(m))))
    inS = np.zeros(256, bool)
    inS[np.array(S64)] = True
    anchor = np.zeros(m, bool)
    anchor[[(root + k * m // NANCH) % m for k in range(NANCH)]] = True
    patched = greedy(s, inS, anchor)
    code = np.where(lit, fb, 257)
    code[patched] = 300
    return dict(m=m, code=code, nr=np.where(patched, nr[nr], nr), bits=bits)


if __name__ == "__main__":
    ids = list(map(int, sys.argv[1:]))
    prev, prev_id = None, None
    for i in ids:
        if SSET != "x1" or os.environ.get("PREV", "1") != "1":
            prev = None
        elif prev_id != i - 1:
            prev = links_only(i - 1) if i > 0 else None
        o, nxt = one(i, prev)
        print(json.dumps(o), flush=True)
        prev, prev_id = nxt, i
