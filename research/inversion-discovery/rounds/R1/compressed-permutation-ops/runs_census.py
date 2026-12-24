"""compressed-permutation-ops: run census of every permutation the family could compress.

ANALYSIS ONLY (sa/T/isa are oracles; nothing here is a charged mechanism).
usage: python3 runs_census.py OUTFILE ID [ID ...]

Definitions (sequence a[0..N-1] of distinct integers):
  asc   = maximal ascending runs      = 1 + #{i: a[i+1] < a[i]}
  strict= maximal strict (+1) runs    = 1 + #{i: a[i+1] != a[i] + 1}   (= IET pieces for a permutation)
  arith = maximal equal-difference runs of diff(a) = 1 + #{i: d[i+1] != d[i]} (upper bound on arithmetic segments)
Permutations measured:
  LF, psi (row -> row);  isa = cycle order (time -> row);
  R = Open's retained rows (thin runs <= 16 + primary); R-rank a in row order;
  psiR (R-rank -> R-rank, next retained row in time); tourR (time order -> R-rank) = cycle order of psiR;
  tR = time map restricted to R, in R-rank order; Q (q-rank -> R-rank), G (R-rank -> q-rank of psiR);
  P1 = word-twin pieces of psiR (census-tour definition, word equality required);
  heads H (L-run starts), LF_H = first head on the LF orbit (head-rank -> head-rank), J = gap in time;
  boundary seeds H u E (E = run tails).
"""
import sys, json, time
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import numpy as np
import blocks as B


def asc(a):
    return int(np.count_nonzero(a[1:] < a[:-1])) + 1 if len(a) else 0


def strict(a):
    return int(np.count_nonzero(a[1:] != a[:-1] + 1)) + 1 if len(a) else 0


def arith(a):
    d = np.diff(a)
    return int(np.count_nonzero(d[1:] != d[:-1])) + 1 if len(d) else 1


def inv(p):
    q = np.empty_like(p)
    q[p] = np.arange(len(p), dtype=p.dtype)
    return q


def census(i):
    b = B.load(i)
    n, p = b.n, b.p
    L = b.L
    sa = b.sa.astype(np.int64)
    lcp = b.lcp.astype(np.int64)
    psi = b.psi()
    lf = b.lf()
    isa = b.isa()
    st, ln, by = b.runs()
    r = len(st)
    out = dict(id=i, n=n, r=r, p=int(p))
    # --- row-level permutations
    out['LF_asc'] = asc(lf); out['LF_strict'] = strict(lf)
    out['psi_asc'] = asc(psi); out['psi_strict'] = strict(psi)
    out['sigma'] = int(len(np.unique(L)))
    out['isa_asc'] = asc(isa); out['isa_strict'] = strict(isa); out['isa_arith'] = arith(isa)
    out['sa_asc'] = asc(sa); out['sa_strict'] = strict(sa)
    # --- R level
    mask = b.open_retained()
    R = np.flatnonzero(mask).astype(np.int64)
    m = len(R)
    out['m'] = m
    tR = sa[R]                      # time map restricted to R, R-rank order
    o = np.argsort(tR, kind='stable')  # tour: o[j] = R-rank of j-th visit
    psiR = np.empty(m, np.int64)
    psiR[o] = np.roll(o, -1)
    l = (tR[psiR] - tR) % n
    l[l == 0] = n
    out['tR_asc'] = asc(tR); out['tR_strict'] = strict(tR); out['tR_arith'] = arith(tR)
    out['psiR_asc'] = asc(psiR); out['psiR_strict'] = strict(psiR)
    out['tourR_asc'] = asc(o); out['tourR_strict'] = strict(o); out['tourR_arith'] = arith(o)
    # word equality of R-adjacent pairs: l equal and LCP(rows R[a], R[a+1]) >= l
    lcp_pad = np.append(lcp, 0)
    idx = R + 1
    lcpR = np.minimum.reduceat(lcp_pad, idx)[:m - 1]  # min lcp over rows (R[a], R[a+1]]
    weq = (l[:-1] == l[1:]) & (lcpR >= l[:-1])
    twin = weq & (psiR[1:] == psiR[:-1] + 1)
    out['P1'] = int(np.count_nonzero(~twin)) + 1
    out['word_breaks'] = int(np.count_nonzero(~weq))
    # descents of psiR inside equal-word pairs (law: psi^l increasing on rows sharing the l-prefix)
    out['psiR_desc_in_equal_word'] = int(np.count_nonzero(weq & (psiR[1:] < psiR[:-1])))
    # Q, G
    qorder = np.lexsort((R, L[R]))        # q-rank -> R-rank  (= Q)
    qrank = inv(qorder)
    G = qrank[psiR]
    out['Q_asc'] = asc(qorder); out['Q_strict'] = strict(qorder)
    out['G_asc'] = asc(G); out['G_strict'] = strict(G)
    out['Qinv_strict'] = strict(qrank)
    # --- heads, LF_H, J
    H = st.astype(np.int64)
    E = (st + ln - 1).astype(np.int64)
    tau = sa[H]
    oh = np.argsort(tau, kind='stable')    # heads in time order (head ranks)
    LFH = np.empty(r, np.int64)
    LFH[oh] = np.roll(oh, 1)               # predecessor in time = first head on the LF orbit
    J = (tau - tau[LFH]) % n
    J[J == 0] = n
    out['LFH_asc'] = asc(LFH); out['LFH_strict'] = strict(LFH)
    psiH = inv(LFH)
    out['psiH_asc'] = asc(psiH); out['psiH_strict'] = strict(psiH)
    out['tauH_asc'] = asc(tau); out['tauH_strict'] = strict(tau)
    out['J_mean'] = float(J.mean()); out['J_eq1'] = int(np.count_nonzero(J == 1))
    out['J_q50'] = float(np.median(J)); out['J_q90'] = float(np.quantile(J, 0.9)); out['J_max'] = int(J.max())
    # J = 1 iff LF(head) is a head (run-level recurrence step with offset 0)
    is_head = np.zeros(n, bool); is_head[H] = True
    out['LFhead_is_head'] = int(np.count_nonzero(is_head[lf[H]]))
    # thin runs, strips a heads-only tour would have to eliminate
    thin = ln <= 16
    out['thin_runs'] = int(np.count_nonzero(thin))
    out['thin_runs_w_ge2'] = int(np.count_nonzero(thin & (ln >= 2)))
    out['thin_nonhead_rows'] = int(ln[thin].sum() - np.count_nonzero(thin))
    out['width1_runs'] = int(np.count_nonzero(ln == 1))
    out['boundary_rows'] = int(len(np.union1d(H, E)))
    return out


if __name__ == '__main__':
    dst = sys.argv[1]
    ids = [int(x) for x in sys.argv[2:]]
    with open(dst, 'a') as f:
        for i in ids:
            t0 = time.time()
            o = census(i)
            o['wall_s'] = round(time.time() - t0, 2)
            f.write(json.dumps(o) + '\n'); f.flush()
            print(json.dumps(o), flush=True)
