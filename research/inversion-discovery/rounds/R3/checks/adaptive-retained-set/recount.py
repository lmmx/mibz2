# Independent recount of M2 (K<=w<=16 removal after LIMIT-16 seal). Analysis oracles sa/T for counting only.
import sys, json, numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools'); import blocks as B
def bands(n, sa, F, Th, CH, rows):
    t = sa[rows]; o = np.argsort(t); tt = t[o]
    nx = np.r_[tt[1:], tt[0] + n]; ell = np.empty(len(rows), np.int64); ell[o] = nx - tt
    a, a2 = rows[:-1], rows[1:]; e, e2 = ell[:-1], ell[1:]; t2 = t[1:]
    lb = Th[t + ell - 1]
    same = np.r_[False, (a2 == a + 1) & (e == e2) & (F[a] == F[a2]) & (CH[t2 + e2] - CH[t2 + 1] == 0) & (lb[:-1] == lb[1:])]
    return t, ell, ~same
K = int(sys.argv[1]); out = []
for i in map(int, sys.argv[2:]):
    b = B.load(i); n = b.n; sa = b.sa.astype(np.int64); L = b.L
    F = np.sort(L, kind='stable'); Th = np.r_[b.T, b.T]
    head = np.r_[True, L[1:] != L[:-1]]; st = np.flatnonzero(head); ln = np.diff(np.r_[st, n])
    isa = np.empty(n, np.int64); isa[sa] = np.arange(n)
    Ht = head[isa].astype(np.int64); CH = np.r_[0, np.cumsum(np.r_[Ht, Ht])]
    rid = np.repeat(np.arange(len(st)), ln)
    R0 = np.repeat(ln <= 16, ln); R0[b.p] = True
    Sr = (ln >= K) & (ln <= 16); Sr[rid[b.p]] = False; Smask = np.repeat(Sr, ln)
    R1 = R0 & ~Smask
    r0 = np.flatnonzero(R0); r1 = np.flatnonzero(R1)
    t0, l0, b0 = bands(n, sa, F, Th, CH, r0); t1, l1, b1 = bands(n, sa, F, Th, CH, r1)
    ell0 = np.full(n, -1); ell0[r0] = l0; bs0 = np.zeros(n, bool); bs0[r0[b0]] = True
    s = r1[b1]; l = l1[b1]; cw = l != ell0[s]; created = int(((~bs0[s]) | cw).sum())
    m0 = np.zeros(2 * n, np.int64); m0[t0] = 1; m0[t0 + n] = 1; P = np.r_[0, np.cumsum(m0)]
    ts = sa[s[cw]]; links = int((P[ts + l[cw]] - P[ts + 1]).sum())
    rec = dict(block=i, K=K, m0=len(r0), removed=int(Smask.sum()), bands0=int(b0.sum()), bands1=int(b1.sum()),
               d_long=int((l1 > 16).sum() - (l0 > 16).sum()), created=created, new_words=int(cw.sum()),
               nw_bytes=int(l[cw].sum()), links=links, s_runs=int(Sr.sum()), thin_runs=int((ln <= 16).sum()))
    out.append(rec); print(json.dumps(rec), flush=True)
T = {k: sum(r[k] for r in out) for k in out[0] if k not in ('block', 'K')}
S = T['removed']
pv = dict(save=2.777, link=7.4 * T['links'] / S, rec=5.92 * T['created'] / S, wire=3.76 * (T['bands1'] - T['bands0']) / S,
          probe=1.33 * T['bands0'] / S, rule=0.282 * T['thin_runs'] / S, trim=0.282 * T['s_runs'] / S, words=(1.02 * T['new_words'] + 0.017 * T['nw_bytes']) / S,
          long=-9.43 * T['d_long'] / S)
pv['margin'] = pv['save'] + pv['long'] - sum(pv[k] for k in ('link', 'rec', 'wire', 'probe', 'rule', 'trim', 'words'))
pv['removed_frac'] = S / T['m0']; pv['need'] = 8.05e6 / (26567581 * pv['removed_frac'])
print(json.dumps({k: round(v, 3) for k, v in pv.items()}))
