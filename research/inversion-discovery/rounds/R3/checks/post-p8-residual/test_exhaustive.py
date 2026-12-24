"""Exhaustive exactness test for P8 with prefix reuse (checker, runs-only replay p8ref.py).

For every L in alphabet^n (all strings, so periodic BWTs and non-BWT columns with several psi cycles are included)
and EVERY primary row p, and LIMIT in {1, 2}:
  (1) plain P8 bands == prefix-reuse bands == prefix+terminal-reuse bands == lane-segmented reuse bands
  (2) == oracle co-travel bands built from psi directly (brute_bands)
  (3) the Open-shaped chase over the band data (words + Q successors) == blocks.plain_inverse(L, p).
Usage: python3 test_exhaustive.py SIGMA NMIN NMAX [limits]"""
import sys, itertools, json, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/checks/post-p8-residual')
import blocks as B
import p8ref as P

sig, nmin, nmax = int(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
limits = [int(x) for x in sys.argv[4].split(',')] if len(sys.argv) > 4 else [1, 2]
t0 = time.time()
tot = dict(cases=0, multi_cycle=0, p_in_thick=0, reused=0, steps=0, term=0, own=0, bands=0, fail=0)
fails = []
for n in range(nmin, nmax + 1):
    for tup in itertools.product(range(sig), repeat=n):
        L = np.array(tup, np.uint8)
        psi = np.argsort(L, kind='stable')
        # cycles of psi
        seen = np.zeros(n, bool); ncyc = 0
        for s in range(n):
            if not seen[s]:
                ncyc += 1
                y = s
                while not seen[y]:
                    seen[y] = True; y = psi[y]
        for p in range(n):
            ref = bytes(B.plain_inverse(L, p).tolist())
            for lim in limits:
                col = P.Col(L, p, lim)
                b0, c0 = P.simulate(col)
                b1, c1 = P.simulate(col, reuse=True)
                b2, c2 = P.simulate(col, reuse=True, term_reuse=True)
                segs = [n // 2] if n >= 4 else None
                b3, c3 = P.simulate(col, reuse=True, term_reuse=True, seg_starts=segs)
                bb = P.brute_bands(L, p, lim)
                out = P.chase_output(col, b0)
                ok = (b0 == b1 == b2 == b3 == bb) and out == ref
                tot['cases'] += 1
                tot['multi_cycle'] += int(ncyc > 1)
                st_ = np.flatnonzero(np.r_[True, L[1:] != L[:-1]]); ln_ = np.diff(np.r_[st_, n])
                k = np.searchsorted(st_, p, side='right') - 1
                tot['p_in_thick'] += int(ln_[k] > lim)
                tot['reused'] += c1['reused']; tot['steps'] += c0['steps']; tot['term'] += c2['term_reused']
                tot['own'] += c1['own']; tot['bands'] += c0['bands']
                if not ok:
                    tot['fail'] += 1
                    if len(fails) < 5:
                        fails.append(dict(L=list(tup), p=p, lim=lim, b0=str(b0), b1=str(b1), b2=str(b2), b3=str(b3),
                                          bb=str(bb), out=list(out), ref=list(ref)))
tot['sec'] = round(time.time() - t0, 1)
print(json.dumps(dict(sigma=sig, n=[nmin, nmax], limits=limits, **tot)))
for f in fails:
    print(json.dumps(f))
