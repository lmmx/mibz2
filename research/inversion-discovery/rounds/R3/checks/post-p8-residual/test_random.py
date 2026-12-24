"""Randomised exactness test on real BWTs (bzip2 cyclic rotation sort, index tie-break) of repetitive and periodic
texts, n up to ~3000, LIMIT in {1,2,3,4,16}; for small n every primary row. Checker for R3 post-p8-residual.
Compares plain P8 / prefix reuse / prefix+terminal reuse / segmented lanes / oracle bands / chase == plain inverse."""
import sys, json, random, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/checks/post-p8-residual')
import blocks as B
import p8ref as P

def bwt(T):
    n = len(T)
    TT = T + T
    rows = sorted(range(n), key=lambda i: TT[i:i + n])     # stable sort => index tie-break (bzip2)
    L = bytes(T[(i - 1) % n] for i in rows)
    p = rows.index(0)
    return np.frombuffer(L, np.uint8).copy(), p

def gen(rng, kind, n):
    if kind == 'rand':
        a = rng.randint(2, 5)
        return bytes(rng.randrange(a) + 97 for _ in range(n))
    if kind == 'lz':            # copies of earlier substrings with mutations
        a = rng.randint(2, 6)
        s = bytearray(rng.randrange(a) + 97 for _ in range(rng.randint(3, 20)))
        while len(s) < n:
            if rng.random() < 0.7 and len(s) > 4:
                st = rng.randrange(len(s)); ln = rng.randint(2, 60)
                s += s[st:st + ln]
            else:
                s.append(rng.randrange(a) + 97)
        return bytes(s[:n])
    if kind == 'runs':          # long equal-byte runs (thick L runs, RLE1-like input)
        a = rng.randint(2, 4)
        s = bytearray()
        while len(s) < n:
            s += bytes([rng.randrange(a) + 97]) * rng.choice([1, 1, 2, 5, 9, 30])
        return bytes(s[:n])
    if kind == 'periodic':      # u^k, u itself repetitive
        u = gen(rng, rng.choice(['rand', 'lz', 'runs']), rng.randint(1, 40))
        k = max(2, n // max(1, len(u)))
        return (u * k)[:len(u) * k]
    if kind == 'fib':           # Sturmian-like: many long bands
        a, b = b'a', b'ab'
        while len(b) < n:
            a, b = b, b + a
        return b[:n]
    raise ValueError(kind)

seed = int(sys.argv[1]) if len(sys.argv) > 1 else 1
budget = float(sys.argv[2]) if len(sys.argv) > 2 else 90
rng = random.Random(seed)
t0 = time.time()
tot = dict(cases=0, fail=0, steps=0, own=0, reused=0, term=0, bands=0, periodic=0, p_thick=0, every_p_cases=0)
fails = []
while time.time() - t0 < budget:
    kind = rng.choice(['rand', 'lz', 'lz', 'runs', 'periodic', 'periodic', 'fib'])
    n = rng.choice([8, 16, 40, 100, 300, 800, 2000])
    T = gen(rng, kind, n)
    n = len(T)
    if n < 2:
        continue
    L, p0 = bwt(T)
    assert bytes(B.plain_inverse(L, p0).tolist()) == T
    plist = [p0] if n > 120 else list(range(n))
    for lim in rng.sample([1, 2, 3, 4, 16], 2):
        for p in plist:
            ref = T if p == p0 else bytes(B.plain_inverse(L, p).tolist())
            col = P.Col(L, p, lim)
            b0, c0 = P.simulate(col)
            b1, c1 = P.simulate(col, reuse=True)
            b2, c2 = P.simulate(col, reuse=True, term_reuse=True)
            segs = sorted(rng.sample(range(n), min(n, 7)))
            b3, c3 = P.simulate(col, reuse=True, term_reuse=True, seg_starts=segs)
            bb = P.brute_bands(L, p, lim) if n <= 800 else b0
            out = P.chase_output(col, b0)
            ok = (b0 == b1 == b2 == b3 == bb) and out == ref
            tot['cases'] += 1; tot['every_p_cases'] += int(len(plist) > 1)
            tot['periodic'] += int(kind == 'periodic')
            st_ = np.flatnonzero(np.r_[True, L[1:] != L[:-1]]); ln_ = np.diff(np.r_[st_, n])
            tot['p_thick'] += int(ln_[np.searchsorted(st_, p, side='right') - 1] > lim)
            for k_, c_ in (('steps', c0['steps']), ('own', c1['own']), ('reused', c1['reused']), ('term', c2['term_reused']), ('bands', c0['bands'])):
                tot[k_] += c_
            if not ok:
                tot['fail'] += 1
                if len(fails) < 3:
                    fails.append(dict(kind=kind, T=T.decode(), p=p, lim=lim, eq=[b0 == b1, b1 == b2, b2 == b3, b0 == bb, out == ref]))
tot['sec'] = round(time.time() - t0, 1)
print(json.dumps(dict(seed=seed, **tot)))
for f in fails:
    print(json.dumps(f))
