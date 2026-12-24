"""R3 adaptive-retained-set: exact P8 band accounting for an ARBITRARY retained mask R (p in R, R a union
of whole maximal L-runs plus p), and the exact per-thin-run marginal of removing one run from Open's R.

ANALYSIS ONLY: sa / isa / T are oracles used for counting (band criterion, return lengths); nothing here is
a charged decoder input.

Band criterion (exact; derivation in ../adaptive-retained-set.md "Exactness"): R-rows a, a+1 (row-adjacent,
both in R) lie in one P8/Open band iff
   F[a] == F[a+1]                       (same first byte)
   ell(a) == ell(a+1)                   (same return length)
   no L-run head among psi^j(a+1), j = 1..ell-1   (rigid co-travel through thick rows)
   T[t(a)+ell-1] == T[t(a+1)+ell-1]     (same last byte -> I-consecutive images, same bucket)
(band_sim.py omits the last-byte test; it matters only when the last thick rows straddle an F-bucket.)
P8 construction counts: steps = sum over band starts of (ell - 1); band finishes = bands; F-table entries =
thick fragments (thick runs split at p).
"""
import sys
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

LONG = 16


class Ctx:
    def __init__(self, i):
        b = B.load(i)
        self.id = i
        self.b = b
        n = b.n
        self.n = n
        self.p = b.p
        self.sa = b.sa.astype(np.int64)
        self.isa = b.isa()
        self.L = b.L
        self.T = b.T
        st, ln, ch = b.runs()
        self.st, self.ln, self.ch = st, ln, ch
        self.nruns = len(st)
        self.runid = np.repeat(np.arange(len(st)), ln)
        head = np.zeros(n, bool)
        head[st] = True
        self.head = head
        Ht = head[self.isa].astype(np.int64)          # head flag by text time
        self.CH = np.concatenate(([0], np.cumsum(np.concatenate((Ht, Ht)))))
        self.F = np.sort(self.L, kind='stable')
        self.Tlast2 = np.concatenate((self.T, self.T))
        self.prun = self.runid[self.p]

    def open_mask(self, limit=16):
        R = np.repeat(self.ln <= limit, self.ln)
        R[self.p] = True
        return R

    def mask_from_runs(self, keep_run):
        """keep_run: bool per maximal run -> row mask (+p)"""
        R = np.repeat(keep_run, self.ln)
        R[self.p] = True
        return R


def analyse(c, R, detail=False):
    """exact P8 counts for retained mask R"""
    n = c.n
    rows = np.flatnonzero(R)
    m = len(rows)
    t = c.sa[rows]
    order = np.argsort(t, kind='stable')
    tt = t[order]
    nxt = np.empty(m, np.int64)
    nxt[:-1] = tt[1:]
    nxt[-1] = tt[0] + n
    ell = np.empty(m, np.int64)
    ell[order] = nxt - tt
    assert int(ell.sum()) == n
    # rho index (in rows array) of the next retained row in time
    rho = np.empty(m, np.int64)
    rho[order] = order[(np.arange(m) + 1) % m]
    # band criterion for pairs (j-1, j)
    same = np.zeros(m, bool)
    a, a2 = rows[:-1], rows[1:]
    ta, ta2 = t[:-1], t[1:]
    e, e2 = ell[:-1], ell[1:]
    hc = c.CH[ta2 + e2] - c.CH[ta2 + 1]
    lastb = c.Tlast2[t + ell - 1]
    same[1:] = (a2 == a + 1) & (e == e2) & (c.F[a] == c.F[a2]) & (hc == 0) & (lastb[:-1] == lastb[1:])
    bs = ~same
    cls = np.where(ell == 1, 0, np.where(ell <= LONG, 1, 2))
    thick = ~R
    prev_thick = np.concatenate(([False], thick[:-1]))
    newrun = np.concatenate(([True], c.L[1:] != c.L[:-1]))
    fstart = thick & (~prev_thick | newrun)
    out = dict(m=int(m), bands=int(bs.sum()), steps=int((ell[bs] - 1).sum()),
               long_visits=int((ell > LONG).sum()), frags=int(fstart.sum()))
    for k, nm in enumerate(('lit', 'short', 'long')):
        out['visits_' + nm] = int((cls == k).sum())
        out['bands_' + nm] = int((bs & (cls == k)).sum())
    # R components (row intervals)
    out['components'] = int((R & ~np.concatenate(([False], R[:-1]))).sum())
    if detail:
        out['_rows'] = rows
        out['_ell'] = ell
        out['_rho'] = rho
        out['_same'] = same
        out['_bs'] = bs
        out['_t'] = t
    return out


def fpieces(c, R):
    """P8 F-piece table size: images of thick fragments and maximal LF(R) blocks, per F bucket"""
    n = c.n
    lf = c.b.lf()
    thick = ~R
    prev_thick = np.concatenate(([False], thick[:-1]))
    newrun = np.concatenate(([True], c.L[1:] != c.L[:-1]))
    fstart = thick & (~prev_thick | newrun)
    fid = np.cumsum(fstart) - 1
    frag = np.where(thick, fid, -1)
    lab = np.empty(n, np.int64)
    lab[lf] = frag
    newp = np.ones(n, bool)
    newp[1:] = (lab[1:] != lab[:-1]) | (c.F[1:] != c.F[:-1])
    return int(newp.sum())


def marginals(c, R=None):
    """exact per-run deltas of removing ONE thin run (all of its rows) from R (default Open's R).
    Returns dict of per-run arrays (indexed by maximal run id) for candidate runs, and a flag array
    `selffeed` (some row of the run returns into the run: formula not applied, use recompute)."""
    if R is None:
        R = c.open_mask()
    A = analyse(c, R, detail=True)
    rows, ell, rho, same, bs = A['_rows'], A['_ell'], A['_rho'], A['_same'], A['_bs']
    m = len(rows)
    rid = c.runid[rows]                      # run of each R row
    # candidate runs: maximal runs wholly in R, not the run containing p
    whole = np.add.reduceat(R.astype(np.int64), c.st) == c.ln
    cand_run = whole.copy()
    cand_run[c.prun] = False
    tk = rid[rho]                            # run containing rho(x)
    is_cand_row = cand_run[rid]              # row belongs to a candidate run
    # self-feeding runs: some row u of U has rho(u) in U
    sf_rows = is_cand_row & (tk == rid)
    selffeed = np.zeros(c.nruns, bool)
    selffeed[rid[sf_rows]] = True
    ok_run = cand_run & ~selffeed
    # ---- build (K, y) affected-row list ----
    j = np.arange(m)
    P = np.flatnonzero(ok_run[tk] & ~(rid == tk))            # predecessors (x with rho(x) in K), x not in K
    KP = tk[P]
    # rows y = j+1 for j in P (pair (j, j+1) may change)
    Y1 = P + 1
    keep = Y1 < m
    Y1, K1 = Y1[keep], KP[keep]
    # row after U: index of last row of U + 1
    # rows array index range of each candidate run: first index of run in rows
    first_idx = np.full(c.nruns, -1, np.int64)
    u_r, u_i = np.unique(rid, return_index=True)
    first_idx[u_r] = u_i
    candK = np.flatnonzero(ok_run)
    Ya = first_idx[candK] + c.ln[candK]
    keep = Ya < m
    Ya, Ka = Ya[keep], candK[keep]
    Kall = np.concatenate((KP, K1, Ka))
    Yall = np.concatenate((P, Y1, Ya))
    key = Kall * (m + 1) + Yall
    key = np.unique(key)
    K = key // (m + 1)
    Y = key % (m + 1)
    # drop rows inside K itself
    inK = rid[Y] == K
    K, Y = K[~inK], Y[~inK]
    # new ell for y
    yinP = tk[Y] == K
    ell_new = ell[Y] + np.where(yinP, ell[rho[Y]], 0)
    # new start flag
    ym1 = Y - 1
    has_prev = ym1 >= 0
    ym1c = np.maximum(ym1, 0)
    prev_adj = has_prev & (rows[ym1c] == rows[Y] - 1) & (rid[ym1c] != K)
    ainP = (tk[ym1c] == K) & prev_adj
    both = ainP & yinP
    one = (ainP ^ yinP) & prev_adj
    # 'both' case: new same = same[y] and same[rho[y]] (pair inside U, rows rho(y)-1, rho(y))
    same_new = np.where(both, same[Y] & same[rho[Y]], np.where(one, False, same[Y]))
    same_new &= prev_adj
    bs_new = ~same_new
    # contributions
    d_bands = bs_new.astype(np.int64) - bs[Y].astype(np.int64)
    d_steps = bs_new * (ell_new - 1) - bs[Y] * (ell[Y] - 1)
    L16 = LONG
    d_long = (ell_new > L16).astype(np.int64) - (ell[Y] > L16)
    # bands of R' that need a NEW record (start moved or word changed) and a NEW word (word changed)
    created = bs_new & (~bs[Y] | (ell_new != ell[Y]))
    neww = bs_new & (ell_new != ell[Y])
    cls_old = np.where(ell[Y] == 1, 0, np.where(ell[Y] <= L16, 1, 2))
    cls_new = np.where(ell_new == 1, 0, np.where(ell_new <= L16, 1, 2))
    nr = c.nruns
    res = {}
    res['d_bands'] = np.bincount(K, d_bands, nr)
    res['d_steps'] = np.bincount(K, d_steps, nr)
    res['d_long'] = np.bincount(K, d_long, nr)
    res['created'] = np.bincount(K, created.astype(np.int64), nr)
    res['new_words'] = np.bincount(K, neww.astype(np.int64), nr)
    res['new_word_bytes'] = np.bincount(K, np.where(neww, ell_new, 0), nr)
    for k, nm in enumerate(('lit', 'short', 'long')):
        res['d_vis_' + nm] = np.bincount(K, (cls_new == k).astype(np.int64) - (cls_old == k), nr)
        res['d_bands_' + nm] = np.bincount(K, (bs_new & (cls_new == k)).astype(np.int64) - (bs[Y] & (cls_old == k)), nr)
    # removed rows of U
    rr = np.flatnonzero(ok_run[rid])
    KU = rid[rr]
    res['d_bands'] -= np.bincount(KU, bs[rr].astype(np.int64), nr)
    res['d_steps'] -= np.bincount(KU, (bs[rr] * (ell[rr] - 1)), nr)
    res['d_long'] -= np.bincount(KU, (ell[rr] > L16).astype(np.int64), nr)
    clsU = np.where(ell[rr] == 1, 0, np.where(ell[rr] <= L16, 1, 2))
    for k, nm in enumerate(('lit', 'short', 'long')):
        res['d_vis_' + nm] -= np.bincount(KU, (clsU == k).astype(np.int64), nr)
        res['d_bands_' + nm] -= np.bincount(KU, (bs[rr] & (clsU == k)).astype(np.int64), nr)
    res['d_m'] = -np.where(ok_run, c.ln, 0)
    res['d_frags'] = ok_run.astype(np.int64)
    res['ok'] = ok_run
    res['selffeed'] = selffeed & cand_run
    res['cand'] = cand_run
    res['base'] = {k: v for k, v in A.items() if not k.startswith('_')}
    res['_A'] = A
    return res


# ---------------- prices (map/prices.md; see adaptive-retained-set.md "Charged budget") ----------------
CH = 1.4331                                   # chase_or_walk pf ns/m (prices.md s3)
SP_M = 0.4934732 * 60.427 / 26.567581         # spell_settle pf m-weight share, ns/visit (s3 count weights)
SP_L = 0.26652676 * 60.427 / 1.707792         # spell_settle pf long-spell share, ns/long visit
WI_M = 0.65376038 * 8.990 / 26.567581         # wiring pf m share (stage_table.out weights)
WI_B = 0.34623962 * 8.990 / 0.827858          # wiring pf band share
VISIT = CH + SP_M + WI_M                      # 2.777
BAND_P8 = 5.92                                # P8 band finish = elim_seal floor 10T (prices.md s3)
BAND = BAND_P8 + WI_B                         # 9.68
FRAG_P8 = 7.79                                # P8 F-table entry = elim_construct floor 10T (prices.md s3)
PASS1_D = 12.1 - 0.86                         # pass1_thick_strip - pass1_thin_run, 10T (prices.md s4, i9p:5167-5174)
STEPS = (1.15, 1.433)                         # labelled CONDITIONAL P8 step allowance


def price(d, step=1.433, pass1=False):
    """ns for a delta dict (x1 if counts are x1)"""
    frag = FRAG_P8 + (PASS1_D if pass1 else 0.0)
    return (VISIT * d['d_m'] + SP_L * d['d_long'] + BAND * d['d_bands'] + step * d['d_steps']
            + frag * d['d_frags'])


def delta_totals(a, b):
    """b - a for analyse() dicts"""
    return {('d_' + k if k != 'm' else 'd_m'): b[k] - a[k] for k in a if not k.startswith('_')}


# ---- model (ii): post-P8 band contraction (no new simulation, no F-table change, no pass1 change) ----
REC = 5.92                                    # new band record = P8 band finish (elim_seal floor 10T), conservative
WCOPY = 1.02                                  # word_copy_le64_avx2 10T per new word (prices.md s4, i9p:5004)
WBYTE = 0.017                                 # word_copy_chunk32_byte 10T per new word byte (i9p:4989)


def price_contract(d):
    """removal priced as band-table surgery after P8 on Open's R (detection charged separately)"""
    return (VISIT * d['d_m'] + SP_L * d['d_long'] + WI_B * d['d_bands'] + REC * d['created']
            + WCOPY * d['new_words'] + WBYTE * d['new_word_bytes'])
