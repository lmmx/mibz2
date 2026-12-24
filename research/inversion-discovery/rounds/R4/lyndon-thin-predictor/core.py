"""R4 lyndon-thin-predictor: shared core (ANALYSIS ONLY; build-free).

Per block: every thin L-run with 2 <= w <= 16 is a T5 group G_0; G_t = LF^t(G_0) while G_{t-1} lies inside one
maximal L-run (same law as R1 e4 chains(); l = number of steps, G_l = first interval that is not inside one run).
For every group we record
  ell  = l (LF interval steps of the T4/T5 chain walk),
  rem  = Open-retained rows in G_1..G_l (the visits an excision removes; R1 check greedy4 'rem'),
  kret = number of t in 1..l with a retained row in G_t (band-space walk steps),
  pin  = the primary row p lies in G_1..G_l,
  run-only features at steps 0..NFEAT: landing run index of G_t's first row, inside flag, offset,
and the (group, row) pairs of retained rows for the groups that could pay on their own at the most permissive
arm (so the union-aware greedy of the check can be replayed exactly without materialising every chain).
`sa`, `T`, `lcp`, `isa` are NOT used. `lf` is used as the analysis shortcut for LF(row) at a run head, which a
decoder computes from runs alone (C[c] + rank_c(head), a per-run constant of Pass 1).
"""
import sys
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B  # noqa: E402

NFEAT = 3
M_X1 = 26_567_581
KCHK = np.array([1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256, 384, 512, 768, 1024], np.int64)


def walk(b, wmin=2, wmax=16, nfeat=NFEAT, tmax=200_000):
    st, ln, by = b.runs()
    n, p = b.n, b.p
    lf = b.lf()
    nr = len(st)
    run_of = np.repeat(np.arange(nr, dtype=np.int64), ln)
    ret = b.open_retained()
    cret = np.concatenate(([0], np.cumsum(ret, dtype=np.int64)))
    idx = np.flatnonzero((ln >= wmin) & (ln <= wmax))
    G = len(idx)
    lo = st[idx].astype(np.int64)
    w = ln[idx].astype(np.int64)
    ell = np.zeros(G, np.int64)
    rem = np.zeros(G, np.int64)
    kret = np.zeros(G, np.int64)
    pin = np.zeros(G, bool)
    Frun = -np.ones((nfeat + 1, G), np.int64)
    Fin = np.zeros((nfeat + 1, G), bool)
    Flo = -np.ones((nfeat + 1, G), np.int64)
    kat = np.zeros((len(KCHK), G), np.int64)   # kret after min(k, l) steps, k in KCHK
    a = np.arange(G)
    t = 0
    while len(a) and t < tmax:
        r0 = run_of[lo[a]]
        inside = run_of[lo[a] + w[a] - 1] == r0
        if t <= nfeat:
            Frun[t, a] = r0
            Fin[t, a] = inside
            Flo[t, a] = lo[a]
        a = a[inside]
        if not len(a):
            break
        lo[a] = lf[lo[a]]
        ell[a] += 1
        c = cret[lo[a] + w[a]] - cret[lo[a]]
        rem[a] += c
        kret[a] += c > 0
        pin[a] |= (lo[a] <= p) & (p < lo[a] + w[a])
        t += 1
        j = np.searchsorted(KCHK, t)
        if j < len(KCHK) and KCHK[j] == t:
            kat[j] = kret
    assert not len(a), "tmax hit"
    for j in range(len(KCHK)):
        if KCHK[j] > t:
            kat[j] = kret
    # groups that stopped before checkpoint k keep their final kret (filled by the loop's later writes)
    ii = np.arange(G)
    nb_l = np.where(idx > 0, ln[np.maximum(idx - 1, 0)], 0)
    nb_r = np.where(idx + 1 < nr, ln[np.minimum(idx + 1, nr - 1)], 0)
    return dict(idx=idx, w=w, c=by[idx].astype(np.int64), ell=ell, rem=rem, kret=kret, pin=pin,
                Frun=Frun, Fin=Fin, Flo=Flo, st=st, ln=ln, by=by, ret=ret, n=n, p=p, m=int(ret.sum()),
                kat=kat, nb_l=nb_l, nb_r=nb_r)


def materialise(b, g, sel, lf=None):
    """(group, row) pairs of retained rows in G_1..G_l for the groups `sel` (indices into g arrays)."""
    st, ln, _ = b.runs()
    lf = b.lf() if lf is None else lf
    nr = len(st)
    run_of = np.repeat(np.arange(nr, dtype=np.int64), ln)
    ret = g['ret']
    lo = st[g['idx'][sel]].astype(np.int64)
    w = g['w'][sel]
    gid = np.asarray(sel, np.int64)
    a = np.arange(len(sel))
    GG, RR, TT = [], [], []
    t = 0
    while len(a):
        r0 = run_of[lo[a]]
        inside = run_of[lo[a] + w[a] - 1] == r0
        a = a[inside]
        if not len(a):
            break
        lo[a] = lf[lo[a]]
        t += 1
        tot = int(w[a].sum())
        base = np.repeat(lo[a], w[a])
        off = np.arange(tot) - np.repeat(np.cumsum(w[a]) - w[a], w[a])
        rows = base + off
        k = ret[rows]
        GG.append(np.repeat(gid[a], w[a])[k])
        RR.append(rows[k])
        TT.append(np.full(int(k.sum()), t, np.int64))
    if not GG:
        z = np.zeros(0, np.int64)
        return z, z, z
    GG = np.concatenate(GG)
    RR = np.concatenate(RR)
    TT = np.concatenate(TT)
    o = np.argsort(GG, kind='stable')
    return GG[o], RR[o], TT[o]


def greedy(n, cand, rem, fr, w, walkcost, GG, RR, VV=3.38, KC=9.4, C0=23.4, order_key=None, excl=None,
           return_contrib=False):
    """R1 check greedy4 replayed: visit groups in decreasing VV*rem*fr - walkcost, accept if
    VV*new*fr > C0 + walkcost + KC*(w-1) (new = rows not covered by accepted groups).
    cand: candidate group indices (must contain every group that can pass the standalone test).
    Returns accepted group indices and (sum new*fr, sum walkcost, sum KC*(w-1), C0*ng, sum KC*w)."""
    bnd_lo = np.searchsorted(GG, cand, 'left')
    bnd_hi = np.searchsorted(GG, cand, 'right')
    key = VV * rem[cand] * fr[cand] - walkcost[cand] if order_key is None else order_key[cand]
    order = np.argsort(-key, kind='stable')
    cov = np.zeros(n, bool)
    acc = []
    contrib = []
    nr = 0.0
    for k in order:
        gi = cand[k]
        if excl is not None and excl[gi]:
            continue
        C = C0 + walkcost[gi] + KC * (w[gi] - 1)
        if VV * rem[gi] * fr[gi] <= C:
            continue
        rr = RR[bnd_lo[k]:bnd_hi[k]]
        new = rr[~cov[rr]]
        if VV * len(new) * fr[gi] > C:
            cov[new] = True
            acc.append(gi)
            nr += len(new) * fr[gi]
            contrib.append(VV * len(new) * fr[gi] - C)
    acc = np.array(acc, np.int64)
    if return_contrib:
        return acc, nr, cov, np.array(contrib, float)
    return acc, nr, cov


def prefix_oracle(n, cand, w, ell, kret, pin, GG, RR, TT, kind, pc, VV=3.38, KC=9.4, C0=23.4):
    """Greedy oracle with OPTIMAL PREFIX excision (T5 with G_k for G_l, exact for any k <= l): each candidate's
    prefix k* maximises VV*fr*rem(k) - walk(k) (walk(k) = pc*k for 'lf', pc*kret(k) for 'bs'); then the check's
    union-aware greedy over those prefixes.  Returns per-group contribution array (0 for unselected)."""
    fr = (w - 1) / w
    lo = np.searchsorted(GG, cand, 'left')
    hi = np.searchsorted(GG, cand, 'right')
    kbest = np.zeros(len(cand), np.int64)
    rbest = np.zeros(len(cand), np.int64)
    vbest = np.full(len(cand), -np.inf)
    for j, (g, a, b) in enumerate(zip(cand.tolist(), lo.tolist(), hi.tolist())):
        t = TT[a:b]
        if not len(t):
            continue
        ut, cnt = np.unique(t, return_counts=True)
        cr = np.cumsum(cnt)
        if kind == 'lf':
            wk = pc * ut
        else:
            wk = pc * np.arange(1, len(ut) + 1)
        v = VV * fr[g] * cr - wk
        i = int(np.argmax(v))
        kbest[j], rbest[j], vbest[j] = ut[i], cr[i], v[i]
    thr = C0 + KC * (w[cand] - 1)
    ok = (vbest > thr) & ~pin[cand]
    order = np.argsort(-(vbest - thr), kind='stable')
    cov = np.zeros(n, bool)
    contrib = np.zeros(len(w))
    for j in order.tolist():
        if not ok[j]:
            continue
        g = int(cand[j])
        rr = RR[lo[j]:lo[j] + rbest[j]]
        new = rr[~cov[rr]]
        walkc = vbest[j] - VV * fr[g] * rbest[j]   # = -walk(k*)
        val = VV * fr[g] * len(new) + walkc - thr[j]
        if val > 0:
            cov[new] = True
            contrib[g] = val
    return contrib
