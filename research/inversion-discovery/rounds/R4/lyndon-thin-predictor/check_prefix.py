"""R4 lyndon-thin-predictor: numeric check of the PREFIX excision law (T5 with G_k for G_l, any 1 <= k <= l).
sigma = pointwise exchange of G_0 and G_k; psi' = sigma o psi.  Checked locally on real blocks (sa, T used as
ORACLES for checking only):  (a) from every row of G_k, psi' returns after exactly k steps, visiting
G_k(j), G_{k-1}(j), .., G_1(j), and spells T[sa - ..) = the length-k left context u_k of s_j = sa[G_0(j)];
(b) all w cycles spell the same u_k;  (c) the residual skip: psi'(LF(G_k(j))) = G_0(j).
usage: python3 check_prefix.py SAMPLES id...
"""
import sys
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from core import walk, B  # noqa: E402


def main(ns, ids):
    rng = np.random.default_rng(7)
    tot = bad = 0
    for i in ids:
        b = B.load(i)
        g = walk(b)
        psi, lf = b.psi(), b.lf()
        F = np.sort(b.L, kind='stable')
        st = g['st']
        sel = np.flatnonzero(g['ell'] >= 1)
        pick = rng.choice(sel, size=min(ns, len(sel)), replace=False)
        for gi in pick.tolist():
            w = int(g['w'][gi])
            l = int(g['ell'][gi])
            k = int(rng.integers(1, l + 1))
            G = [np.arange(st[g['idx'][gi]], st[g['idx'][gi]] + w)]
            for t in range(k):
                G.append(lf[G[-1]])
                if t + 1 < k:
                    assert (np.diff(G[-1]) == 1).all()       # inside one run => contiguous image
            G0, Gk = G[0], G[k]
            sig = {}
            for a_, c_ in zip(G0.tolist(), Gk.tolist()):
                sig[a_] = c_
                sig[c_] = a_

            def psip(y):
                z = int(psi[y])
                return sig.get(z, z)
            words = []
            ok = True
            for j in range(w):
                y = int(Gk[j])
                seq = [y]
                for _ in range(k):
                    y = psip(y)
                    seq.append(y)
                ok &= seq[-1] == seq[0] and len(set(seq[:-1])) == k
                ok &= all(seq[s] == int(G[k - s][j]) for s in range(k))
                word = bytes(F[seq[:-1]].tolist())
                s0 = int(b.sa[G0[j]])
                ok &= word == bytes(b.T[[(s0 - k + q) % b.n for q in range(k)]].tolist())
                words.append(word)
                ok &= psip(int(lf[Gk[j]])) == int(G0[j])
            ok &= len(set(words)) == 1
            tot += 1
            bad += not ok
        print(f'block {i}: groups checked {len(pick)}', flush=True)
    print(f'prefix excision law: {tot} (group, k) cases, {bad} failures')


if __name__ == '__main__':
    main(int(sys.argv[1]), [int(x) for x in sys.argv[2:]])
