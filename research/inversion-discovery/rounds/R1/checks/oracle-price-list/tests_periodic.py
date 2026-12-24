#!/usr/bin/env python3
"""Periodic blocks T = u^k (k >= 2): for EVERY tie order of the equal rotations (all permutations inside
each group of identical rotations), check (a) whether the decoder's stable LF equals isa[sa-1] and (b)
whether the Phi-BMS reconstruction (cuts at sa[L-run heads] + 0, source sa[isa[s]-1], explicit at
F-bucket heads) is byte-exact. Binary/ternary non-primitive strings, n <= 8. -> out/tests_periodic.json"""
import itertools, json, sys
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R1/checks/oracle-price-list')
from tests_small import primitive  # noqa: E402


def phi_ok(T, sa):
    n = len(T); Tn = np.array(T, np.uint8); sa64 = np.array(sa, np.int64)
    isa = np.empty(n, np.int64); isa[sa64] = np.arange(n)
    Lc = Tn[(sa64 - 1) % n]
    head = np.ones(n, bool); head[1:] = Lc[1:] != Lc[:-1]
    cuts = np.unique(np.append(sa64[np.flatnonzero(head)], 0)); pln = np.diff(np.append(cuts, n))
    prow = isa[cuts]; pq = np.where(prow > 0, sa64[np.maximum(prow - 1, 0)], -1)
    F = np.sort(Lc, kind='stable'); fh = np.ones(n, bool); fh[1:] = F[1:] != F[:-1]
    pos = np.arange(n); pidx = np.repeat(np.arange(len(cuts)), pln)
    srcpos = (pq[pidx] + pos - cuts[pidx]) % n
    valid = pq[pidx] >= 0
    lf_ok = (np.argsort(np.argsort(Lc, kind='stable'), kind='stable') == isa[(sa64 - 1) % n]).all()
    return bool(not (valid & (Tn[srcpos] != Tn[pos]) & ~fh[isa[pos]]).any()), bool(lf_ok)


res = dict(strings=0, any_order_lf_consistent=0, index_order_phi_ok=0, some_order_phi_ok=0, all_orders_phi_ok=0)
for sigma, nmax in ((2, 8), (3, 6)):
    for n in range(2, nmax + 1):
        for T in itertools.product(range(sigma), repeat=n):
            T = list(T)
            if primitive(T):
                continue
            res['strings'] += 1
            rots = [tuple(T[i:] + T[:i]) for i in range(n)]
            keys = sorted(set(rots))
            groups = [[i for i in range(n) if rots[i] == k] for k in keys]
            oks, lfs = [], []
            for perm in itertools.product(*[list(itertools.permutations(g)) for g in groups]):
                sa = [i for g in perm for i in g]
                ok, lf = phi_ok(T, sa)
                oks.append(ok); lfs.append(lf)
            idx_sa = [i for g in groups for i in g]
            res['index_order_phi_ok'] += int(phi_ok(T, idx_sa)[0])
            res['any_order_lf_consistent'] += int(any(lfs))
            res['some_order_phi_ok'] += int(any(oks))
            res['all_orders_phi_ok'] += int(all(oks))
print(json.dumps(res))
json.dump(res, open('/home/user/mibz2/research/inversion-discovery/rounds/R1/checks/oracle-price-list/out/tests_periodic.json', 'w'), indent=1)
