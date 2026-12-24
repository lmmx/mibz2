"""orbit-ruling-sets: structural rulers, segment dedup, twin strands (R1, build-free).

ANALYSIS ONLY: sa, lcp, T are oracles used to MEASURE what a decoder could discover; every quantity a
decoder would use is labelled with its chase-free source.

Definitions (tools/blocks.py conventions):
  R = Open retained rows (maximal L runs <= 16, plus primary p); R-order = row order on R, ranks a in [0,m).
  psiR(a) = R-rank of the next retained visit (forward first return); W(a) = return word, ell(a) = |W(a)|.
  twin[a] (pair (a, a+1)): ell equal, lcp >= ell, psiR(a+1) = psiR(a) + 1.   [chase-free: wired links]
  strand start: twin[a] and not twin[psiR^-1(a)].                            [chase-free: inverse links]
  Ruler set S (mask over R-ranks; primary always included). Segment = tour from a ruler to the next.
  Skip model (translation dedup, the only chase-free successor source at the R level):
     U(S) = sum over strands (lambda - i_S)+, i_S = first strand step whose right-member row is in S.
     net units = U(S) - |S|   (walked visits m - U(S), plus |S| ruler-cycle hops).
  Content model (generous ceiling, successors NOT available to a decoder): segments with equal bytes
     emitted once; copied visits/bytes = all but the first of each content class.
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

M64 = 1 << 64
BASES = (0x9E3779B97F4A7C15, 0xC2B2AE3D27D4EB4F)  # odd


def prefix_hasher(T):
    """returns h(i, L) for segments of T2 = T||T, 0 <= i < n, 1 <= L <= n (two 64-bit poly hashes)"""
    T2 = (np.concatenate([T, T]).astype(np.uint64) + np.uint64(1))
    N2 = len(T2)
    tabs = []
    with np.errstate(over="ignore"):
        for base in BASES:
            binv = pow(base, -1, M64)
            one = np.ones(1, np.uint64)
            bp = np.concatenate((one, np.cumprod(np.full(N2, base, dtype=np.uint64), dtype=np.uint64)))
            bi = np.concatenate((one, np.cumprod(np.full(N2, binv, dtype=np.uint64), dtype=np.uint64)))
            Q = T2 * bi[:N2]
            P = np.concatenate((np.zeros(1, np.uint64), np.cumsum(Q, dtype=np.uint64)))
            assert bp.dtype == np.uint64 and P.dtype == np.uint64
            tabs.append((bp, P))

    def h(i, L):
        out = []
        with np.errstate(over="ignore"):
            for bp, P in tabs:
                out.append((P[i + L] - P[i]) * bp[i])
        return out

    return h


def qstats(v):
    v = np.asarray(v)
    if len(v) == 0:
        return dict(n=0)
    return dict(n=int(len(v)), mean=float(v.mean()), p50=float(np.percentile(v, 50)),
                p90=float(np.percentile(v, 90)), p99=float(np.percentile(v, 99)), max=int(v.max()),
                sum=int(v.sum()))


def prep(b):
    n = b.n
    mask = b.open_retained()
    R = np.flatnonzero(mask)
    m = len(R)
    rank_of = np.full(n, -1, np.int64)
    rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask)
    assert tt[0] == 0 and tr[0] == b.p
    trk = rank_of[tr]
    jof = np.empty(m, np.int64)
    jof[trk] = np.arange(m)
    psiR = trk[(jof + 1) % m]
    inv = np.empty(m, np.int64)
    inv[psiR] = np.arange(m)
    ell = tl[jof]
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)
    eqw = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1])
    twin = np.zeros(m, bool)
    twin[:-1] = eqw & (psiR[1:] == psiR[:-1] + 1)
    start = twin & ~twin[inv]
    Lr = b.L[R]
    Fr = b.F()[R]
    # Open maximal bands (census definition): R-consecutive, equal word, qrank-consecutive targets
    order = np.lexsort((R, Lr))
    qrank = np.empty(m, np.int64)
    qrank[order] = np.arange(m)
    qn = qrank[psiR]
    band_un = eqw & (qn[1:] == qn[:-1] + 1)
    band_start = np.ones(m, bool)
    band_start[1:] = ~band_un
    # twins in qrank coordinates (single coordinate, for comparison): pairs consecutive in qrank
    qa = order[:-1]
    qb = order[1:]
    lo = np.minimum(qa, qb)
    hi = np.maximum(qa, qb)
    # lcp between arbitrary R-ranks lo < hi via sparse table on lcpR
    st = [lcpR]
    k = 1
    while (1 << k) <= len(lcpR):
        prev = st[-1]
        half = 1 << (k - 1)
        st.append(np.minimum(prev[:-half], prev[half:]))
        k += 1

    def rmq(i, j):  # min lcpR[i..j-1], i < j
        L = j - i
        kk = np.floor(np.log2(L)).astype(np.int64)
        res = np.empty(len(i), np.int64)
        for v in np.unique(kk):
            s = kk == v
            res[s] = np.minimum(st[v][i[s]], st[v][j[s] - (1 << v)])
        return res

    lq = rmq(lo, hi)
    twinQ = (ell[qa] == ell[qb]) & (lq >= ell[qa]) & (qrank[psiR[qb]] == qrank[psiR[qa]] + 1)
    return dict(b=b, n=n, m=m, R=R, rank_of=rank_of, tt=tt, tl=tl, trk=trk, jof=jof, psiR=psiR, inv=inv,
                ell=ell, lcpR=lcpR, twin=twin, start=start, Lr=Lr, Fr=Fr, band_start=band_start,
                twinQ=int(twinQ.sum()), rmq=rmq)


def strand_scan(P, S):
    """per strand: lambda (twin steps), first step whose right member is in S (-1 if none),
    and per-strand skipped visits/bytes split by word class for the S-anchored part"""
    psiR, twin, ell = P["psiR"], P["twin"], P["ell"]
    a0 = np.flatnonzero(P["start"])
    ns = len(a0)
    lam = np.zeros(ns, np.int64)
    first = np.full(ns, -1, np.int64)
    skip_v = np.zeros(ns, np.int64)
    skip_b = np.zeros(ns, np.int64)
    skip_lit = np.zeros(ns, np.int64)
    skip_long = np.zeros(ns, np.int64)
    idx = np.arange(ns)
    cur = a0
    k = 0
    while len(idx):
        lam[idx] += 1
        x = cur + 1
        hit = S[x] & (first[idx] < 0)
        first[idx[hit]] = k
        anch = first[idx] >= 0
        ii = idx[anch]
        xx = x[anch]
        skip_v[ii] += 1
        skip_b[ii] += ell[xx]
        skip_lit[ii] += ell[xx] == 1
        skip_long[ii] += ell[xx] > 16
        nxt = psiR[cur]
        ok = twin[nxt]
        idx = idx[ok]
        cur = nxt[ok]
        k += 1
        if k > P["m"]:
            raise RuntimeError("strand did not terminate")
    return lam, first, skip_v, skip_b, skip_lit, skip_long


def content_model(P, S, h):
    """segments of ruler set S in tour order; content classes by (len, hash1, hash2)"""
    m, n, tt, trk = P["m"], P["n"], P["tt"], P["trk"]
    J = np.flatnonzero(S[trk])  # visit indices of rulers (J[0] == 0 since primary is a ruler)
    assert J[0] == 0
    Jn = np.append(J[1:], m)
    tau = Jn - J
    t0 = tt[J]
    t1 = np.append(tt[J[1:]], n)
    blen = t1 - t0
    h1, h2 = h(t0, blen)
    key = np.stack([blen.astype(np.uint64), h1, h2], axis=1)
    _, inv_k, cnt = np.unique(key, axis=0, return_inverse=True, return_counts=True)
    inv_k = inv_k.ravel()
    # first occurrence (in tour order) of each class is emitted; the rest copied
    firstpos = np.full(len(cnt), len(J), np.int64)
    np.minimum.at(firstpos, inv_k, np.arange(len(J)))
    copied = np.arange(len(J)) != firstpos[inv_k]
    return dict(S=int(len(J)), seg_visits=qstats(tau), seg_bytes=qstats(blen), classes=int(len(cnt)),
                copied_segs=int(copied.sum()), copied_visits=int(tau[copied].sum()),
                copied_bytes=int(blen[copied].sum()), copied_segs_tau1=int((copied & (tau == 1)).sum()),
                copied_visits_tau_ge2=int(tau[copied & (tau >= 2)].sum()),
                copied_segs_tau_ge2=int((copied & (tau >= 2)).sum()))


def selection(P, lam):
    """can a chase-free feature at the strand start select the long strands?  (lam from strand order)"""
    m, ell, twin, lcpR = P["m"], P["ell"], P["twin"], P["lcpR"]
    a0 = np.flatnonzero(P["start"])
    rid = np.concatenate(([0], np.cumsum(~twin[:-1])))  # twin runs in R-order: rows joined by twin pairs
    gw = np.bincount(rid)[rid]                          # width of the twin group holding the row
    bid = np.cumsum(P["band_start"]) - 1
    bw = np.bincount(bid)[bid]
    feats = dict(ell=ell[a0], gw=gw[a0], band=bw[a0], lcp_ORACLE=np.append(lcpR, 0)[a0])
    out = {}
    for f, v in feats.items():
        rows = []
        for thr in (2, 4, 8, 17, 32, 64, 256):
            sel = v >= thr
            if sel.sum() == 0:
                continue
            S = np.zeros(m, bool)
            S[a0[sel] + 1] = True
            S[P["rank_of"][P["b"].p]] = True
            l2, first, sv, sb, sl, slong = strand_scan(P, S)
            rows.append(dict(thr=thr, rulers=int(S.sum()), U=int(sv.sum()), net=int(sv.sum() - S.sum()),
                             sel_strands=int(sel.sum()), sel_mass=int(lam[sel].sum()),
                             skip_bytes=int(sb.sum()), skip_literal=int(sl.sum()), skip_long=int(slong.sum())))
        out[f] = rows
    lazy = {}
    for L in (1, 2, 4, 8, 16, 32):
        sel = lam > L
        lazy[str(L)] = dict(claims=int(sel.sum()), U=int((lam[sel] - L).sum()))
    out["lazy"] = lazy
    return out


def families(P):
    m, b, R = P["m"], P["b"], P["R"]
    pr = P["rank_of"][b.p]
    fam = {}

    def add(name, S):
        S = S.copy()
        S[pr] = True
        fam[name] = S

    add("all_R", np.ones(m, bool))
    # prefix rulers: retained rows whose rotation starts with byte c (F bucket; chase-free from C)
    cF = np.bincount(P["Fr"], minlength=256)
    topF = np.argsort(-cF)
    add("F_top1", P["Fr"] == topF[0])
    add("F_top4", np.isin(P["Fr"], topF[:4]))
    # a byte whose share of R is closest to 1/8 and 1/32
    for d in (8, 32):
        c = int(np.argmin(np.abs(cF - m / d)))
        add(f"F_near1_{d}", P["Fr"] == c)
    # L-byte rulers: thin rows of byte c (Pass 1 thin queues)
    cL = np.bincount(P["Lr"], minlength=256)
    topL = np.argsort(-cL)
    add("L_top1", P["Lr"] == topL[0])
    add("L_top4", np.isin(P["Lr"], topL[:4]))
    # R-order stride
    for k in (2, 4, 8, 16, 32):
        add(f"stride_{k}", np.arange(m) % k == 0)
    # thin-run heads (rows starting a maximal L run, among retained rows)
    rows = R
    head = np.ones(m, bool)
    head[1:] = ~((rows[1:] == rows[:-1] + 1) & (b.L[rows[1:]] == b.L[rows[:-1]]))
    add("run_heads", head)
    # Open maximal band starts (known after seal)
    add("band_starts", P["band_start"])
    # strand-start right members (links + inverse links)
    S6 = np.zeros(m, bool)
    S6[np.flatnonzero(P["start"]) + 1] = True
    add("strand_starts", S6)
    # oracle (NOT structural): time-aligned rulers every k visits
    for k in (2, 4, 8, 16):
        S = np.zeros(m, bool)
        S[P["trk"][np.arange(0, m, k)]] = True
        add(f"ORACLE_time_{k}", S)
    return fam


def run_block(i):
    T0 = time.time()
    b = B.load(i)
    P = prep(b)
    m, n = P["m"], P["n"]
    out = dict(id=i, n=n, m=m, twins=int(P["twin"].sum()), strands=int(P["start"].sum()),
               maximal_bands=int(P["band_start"].sum()), twinsQ=P["twinQ"],
               visits_literal=int((P["ell"] == 1).sum()), visits_long=int((P["ell"] > 16).sum()))
    h = prefix_hasher(b.T)
    fams = families(P)
    lam_all = None
    out["fam"] = {}
    for name, S in fams.items():
        lam, first, sv, sb, sl, slong = strand_scan(P, S)
        if lam_all is None:
            lam_all = lam
            out["lambda"] = qstats(lam)
            out["lambda_hist"] = {str(t): int((lam >= t).sum()) for t in (1, 2, 4, 8, 16, 32, 64, 128)}
            out["lambda_mass_ge"] = {str(t): int(lam[lam >= t].sum()) for t in (1, 2, 4, 8, 16, 32, 64, 128)}
        anch = first >= 0
        U = int((lam[anch] - first[anch]).sum())
        assert U == int(sv.sum())
        cm = content_model(P, S, h)
        cm.update(U=U, net_units=U - int(S.sum()), skip_bytes=int(sb.sum()), skip_literal=int(sl.sum()),
                  skip_long=int(slong.sum()), exploited_strands=int(anch.sum()))
        out["fam"][name] = cm
    out["select"] = selection(P, lam_all)
    out["secs"] = time.time() - T0
    return out


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1:]]
    for i in ids:
        r = run_block(i)
        print(json.dumps(r), flush=True)
