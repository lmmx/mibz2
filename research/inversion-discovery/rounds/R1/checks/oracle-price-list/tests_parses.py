#!/usr/bin/env python3
"""Exhaustive small tests of the candidate's other parses (checker for R1 oracle-price-list).
D. lzend.lzend vs a brute-force greedy LZ-End (every binary string n = 1..12, ternary n = 1..8).
E. bms_sched.schedule (exact sweep law, its own asserts) and a copy of bms_resolve.resolve (T[cur] == T)
   for lex-parse and Phi-BMS on every PRIMITIVE binary string n = 2..11 and ternary n = 2..7.
"""
import itertools, json, sys
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/map/census-text')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R1/oracle-price-list')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R1/checks/oracle-price-list')
import ct  # noqa: E402
from lzend import lzend  # noqa: E402
import bms_sched  # noqa: E402
from tests_small import rot_sa, primitive  # noqa: E402


def brute_lzend(T):
    n, p, ends, out = len(T), 0, [], []
    while p < n:
        best = 0
        for e in ends:
            for l in range(min(e + 1, n - p), 0, -1):
                if T[p:p + l] == T[e - l + 1:e + 1]:
                    best = max(best, l); break
        ln = best + 1 if p + best < n else best
        out.append((p, ln, best)); ends.append(p + ln - 1); p += ln
    return out


def resolve(st, ln, q, ex, n, T):   # copy of bms_resolve.resolve (that module runs on import)
    pidx = np.repeat(np.arange(len(st)), ln)
    pos = np.arange(n, dtype=np.int64)
    src = np.where(q[pidx] >= 0, (q[pidx] + pos - st[pidx]) % n, pos)
    src[ex] = pos[ex]
    cur = src.copy()
    act = np.flatnonzero((cur > pos) & ~ex[cur])
    it = 0
    while len(act) and it < 200000:
        cur[act] = src[cur[act]]
        act = act[(cur[act] > act) & ~ex[cur[act]]]
        it += 1
    return bool(len(act) == 0 and (T[cur] == T).all())


res = dict(D_strings=0, D_bad=0, D_src_bad=0, E_strings=0, E_sched_fail=0, E_resolve_fail=0, examples=[])
for sigma, nmax in ((2, 12), (3, 8)):
    for n in range(1, nmax + 1):
        for T in itertools.product(range(sigma), repeat=n):
            T = list(T)
            st, ln, q, cl = lzend(np.array(T, np.uint8))
            got = list(zip(st.tolist(), ln.tolist(), cl.tolist()))
            res['D_strings'] += 1
            if got != brute_lzend(T):
                res['D_bad'] += 1
                if len(res['examples']) < 5:
                    res['examples'].append(('D', T, got))
            for s_, c_, q_ in zip(st.tolist(), cl.tolist(), q.tolist()):
                if c_ and T[s_:s_ + c_] != T[q_:q_ + c_]:
                    res['D_src_bad'] += 1
for sigma, nmax in ((2, 11), (3, 7)):
    for n in range(2, nmax + 1):
        for T in itertools.product(range(sigma), repeat=n):
            T = list(T)
            if not primitive(T):
                continue
            Tn = np.array(T, np.uint8)
            sa, lcp = rot_sa(T)
            sa64 = sa.astype(np.int64)
            isa = np.empty(n, np.int64); isa[sa64] = np.arange(n)
            lst, lln = ct.lex_parse(sa, lcp, isa)
            lrow = isa[lst]
            llit = (lrow == 0) | (lcp[lrow] == 0)
            lq = np.where(llit, -1, sa64[np.maximum(lrow - 1, 0)])
            lex = np.zeros(n, bool); lex[lst[llit]] = True
            Lc = Tn[(sa64 - 1) % n]
            head = np.ones(n, bool); head[1:] = Lc[1:] != Lc[:-1]
            pst = np.unique(np.append(sa64[np.flatnonzero(head)], 0)); pln = np.diff(np.append(pst, n))
            prow = isa[pst]; pq = np.where(prow > 0, sa64[np.maximum(prow - 1, 0)], -1)
            F = np.sort(Lc, kind='stable'); fh = np.ones(n, bool); fh[1:] = F[1:] != F[:-1]
            pex = fh[isa[np.arange(n)]]
            res['E_strings'] += 1
            for name, (a, b, c, d) in (('lex', (lst, lln, lq, lex)), ('phi', (pst, pln, pq, pex))):
                try:
                    bms_sched.schedule(a, b, c, d, n)
                except AssertionError as e:
                    res['E_sched_fail'] += 1
                    if len(res['examples']) < 8:
                        res['examples'].append(('E_sched', name, T, str(e)))
                if not resolve(a, b, c, d, n, Tn):
                    res['E_resolve_fail'] += 1
                    if len(res['examples']) < 8:
                        res['examples'].append(('E_res', name, T))
print(json.dumps(res, indent=1))
json.dump(res, open('/home/user/mibz2/research/inversion-discovery/rounds/R1/checks/oracle-price-list/out/tests_parses.json', 'w'), indent=1, default=str)
