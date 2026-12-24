#!/usr/bin/env python3
"""Small exhaustive tests (checker for R1 oracle-price-list). Build-free.

A. census-text's LZ77 machinery (ct.lpf + ct.greedy on the rotation SA, and census.most_recent_source)
   against brute-force LZ77 on EVERY binary string n = 2..12 and ternary n = 2..8 (every rotation of every
   cyclic string = every origPtr of its BWT), periodic strings included (ties broken by index).
B. The Phi-BMS lemma (cuts at sa[L-run heads] + 0, source Phi(s) = sa[isa[s]-1], byte-exact except at
   F-bucket heads) on the same strings, primitive and periodic separately.
C. Decoder semantics on EVERY (L, p) for binary L n = 1..11 and ternary n = 1..7: the walk output W of the
   Python reference (blocks.plain_inverse); LZ77 copy decode of W == W; RLE1 expansion + CRC of the copy
   decode == those of W; count inputs whose psi is multi-cycle and whose p-cycle length does not divide n.
"""
import itertools, sys, json
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/map/census-text')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R1/oracle-price-list')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R1/checks/oracle-price-list')
import blocks as B  # noqa: E402
import ct  # noqa: E402
import census  # noqa: E402
import lz77_indep as Z  # noqa: E402


def brute_lz(T):
    n = len(T); t = 0; out = []
    while t < n:
        best, src = 0, -1
        for j in range(t):
            k = 0
            while t + k < n and T[j + k] == T[t + k]:
                k += 1
            if k > 0 and k >= best:
                best, src = k, j
        out.append((t, best, src)); t += max(best, 1)
    return out


def rot_sa(T):
    n = len(T)
    rots = [tuple(T[i:] + T[:i]) for i in range(n)]
    sa = sorted(range(n), key=lambda i: (rots[i], i))
    lcp = [0] * n
    for r in range(1, n):
        a, b = rots[sa[r - 1]], rots[sa[r]]
        k = 0
        while k < n and a[k] == b[k]:
            k += 1
        lcp[r] = k
    return np.array(sa, np.uint32), np.array(lcp, np.uint32)


def primitive(T):
    n = len(T)
    return all(T != T[d:] + T[:d] for d in range(1, n) if n % d == 0)


def test_A_B():
    res = dict(A_strings=0, A_bad_len=0, A_bad_src=0, B_prim=0, B_prim_bad=0, B_per=0, B_per_bad=0, examples=[])
    for sigma, nmax in ((2, 12), (3, 8)):
        for n in range(2, nmax + 1):
            for T in itertools.product(range(sigma), repeat=n):
                T = list(T)
                sa, lcp = rot_sa(T)
                LPF, SRC, _ = ct.lpf(sa, lcp)
                st, ln = ct.greedy(LPF)
                exp = brute_lz(T)
                res['A_strings'] += 1
                if [(int(a), int(b)) for a, b in zip(st, ln)] != [(a, max(b, 1)) for a, b, _ in exp] or \
                   [int(LPF[a]) for a in st] != [b for _, b, _ in exp]:
                    res['A_bad_len'] += 1
                    if len(res['examples']) < 5:
                        res['examples'].append(('A', T, list(zip(st.tolist(), ln.tolist())), exp))
                    continue
                isa = np.empty(n, np.int64); isa[sa.astype(np.int64)] = np.arange(n)
                cp = LPF[st] > 0
                if cp.any():
                    qq, _ = census.most_recent_source(sa, lcp, isa, st[cp], ln[cp])
                    want = [s for (_, b, s) in exp if b > 0]
                    if qq.tolist() != want:
                        res['A_bad_src'] += 1
                        if len(res['examples']) < 5:
                            res['examples'].append(('Asrc', T, qq.tolist(), want))
                # B: Phi-BMS lemma
                Tn = np.array(T, np.uint8)
                Lc = Tn[(sa.astype(np.int64) - 1) % n]
                head = np.ones(n, bool); head[1:] = Lc[1:] != Lc[:-1]
                rst = np.flatnonzero(head)
                sa64 = sa.astype(np.int64)
                cuts = np.unique(np.append(sa64[rst], 0))
                pln = np.diff(np.append(cuts, n))
                prow = isa[cuts]
                pq = np.where(prow > 0, sa64[np.maximum(prow - 1, 0)], -1)
                F = np.sort(Lc, kind='stable')
                fhead = np.ones(n, bool); fhead[1:] = F[1:] != F[:-1]
                pos = np.arange(n)
                pidx = np.repeat(np.arange(len(cuts)), pln)
                srcpos = (pq[pidx] + pos - cuts[pidx]) % n
                valid = pq[pidx] >= 0
                mism = valid & (Tn[srcpos] != Tn[pos]) & ~fhead[isa[pos]]
                key = 'B_prim' if primitive(T) else 'B_per'
                res[key] += 1
                if mism.any():
                    res[key + '_bad'] += 1
                    if len(res['examples']) < 8:
                        res['examples'].append((key, T, int(mism.sum())))
    return res


def rle1_crc(W):
    """bzip2 RLE1 decode of a pre-RLE1 byte stream + bzip2 CRC (MSB-first, poly 0x04c11db7).
    returns (bytes or None on overrun-like malformed count, crc)"""
    out = bytearray()
    i, n = 0, len(W)
    run = 0
    last = None
    while i < n:
        c = W[i]
        if run == 4:
            out.extend([last] * c)
            run = 0; last = None
            i += 1
            continue
        if c == last:
            run += 1
        else:
            last = c; run = 1
        out.append(c)
        i += 1
    crc = 0xffffffff
    for b in out:
        crc ^= b << 24
        for _ in range(8):
            crc = ((crc << 1) ^ 0x04c11db7) & 0xffffffff if crc & 0x80000000 else (crc << 1) & 0xffffffff
    return bytes(out), crc ^ 0xffffffff


def test_C():
    res = dict(inputs=0, bad_decode=0, bad_settle=0, multicycle=0, p_cycle_not_dividing_n=0, single_cycle=0)
    for sigma, nmax in ((2, 11), (3, 7)):
        for n in range(1, nmax + 1):
            for Lt in itertools.product(range(sigma), repeat=n):
                L = np.array(Lt, np.uint8)
                psi = np.argsort(L, kind='stable')
                # cycle structure of psi
                seen = np.zeros(n, bool); cyc = np.full(n, -1); ncyc = 0; clen = {}
                for s in range(n):
                    if not seen[s]:
                        x = s; c = 0
                        while not seen[x]:
                            seen[x] = True; cyc[x] = ncyc; x = psi[x]; c += 1
                        clen[ncyc] = c; ncyc += 1
                for p in range(n):
                    W = B.plain_inverse(L, p)
                    st, ln, sr = Z.lz77(W) if n > 1 else (np.array([0]), np.array([0]), np.array([-1]))
                    res['inputs'] += 1
                    if Z.verify(W, st, ln, sr) != 0:
                        res['bad_decode'] += 1
                    # rebuild from the parse alone (no access to W except literal bytes) and settle
                    D = np.zeros(n, np.uint8)
                    for s, l, q in zip(st.tolist(), ln.tolist(), sr.tolist()):
                        if l == 0:
                            D[s] = W[s]
                        else:
                            for k in range(l):
                                D[s + k] = D[q + k]
                    if rle1_crc(bytes(D)) != rle1_crc(bytes(W)):
                        res['bad_settle'] += 1
                    if ncyc > 1:
                        res['multicycle'] += 1
                        if n % clen[cyc[p]] != 0:
                            res['p_cycle_not_dividing_n'] += 1
                    else:
                        res['single_cycle'] += 1
    return res


if __name__ == '__main__':
    ra = test_A_B()
    print(json.dumps({k: v for k, v in ra.items() if k != 'examples'}), flush=True)
    for e in ra['examples']:
        print('EXAMPLE', e)
    rc = test_C()
    print(json.dumps(rc), flush=True)
    json.dump(dict(AB={k: v for k, v in ra.items() if k != 'examples'}, AB_examples=[str(e) for e in ra['examples']], C=rc),
              open('/home/user/mibz2/research/inversion-discovery/rounds/R1/checks/oracle-price-list/out/tests_small.json', 'w'), indent=1)
