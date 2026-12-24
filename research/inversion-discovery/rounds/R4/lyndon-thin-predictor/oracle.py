"""R4 lyndon-thin-predictor, step 1 (ANALYSIS ONLY): the R1-check greedy4 oracle replayed on fresh blocks, with the
chain-walk price PC swept over the check's allowance (1.43 ns = one chase step) and the P9 realised interval-walk
prices (2.85 ns = P9.3 exact AVX2 gather per event on L1/L2 tables; 7.9 ns = P9 scalar bookkeeping-free floor),
plus a band-space walk variant (2 lookups per retained step).  Saves per-block npz (features, labels, pairs)
for predict.py.

usage: python3 oracle.py OUTDIR id [id ...]
"""
import sys
import time
import numpy as np
from core import walk, materialise, greedy, B, M_X1

VV, KC = 3.38, 9.4
S_ARMS = (0.0, 5.5, 11.0)
WALK_ARMS = (('lf', 1.43), ('lf', 2.85), ('lf', 5.4), ('lf', 7.9), ('bs', 5.7))


def main(outdir, ids):
    tot = {}
    Mtot = 0
    print('id\tm\tthin2_16\tl>=2\tcand\tpairs\tsec')
    for i in ids:
        t0 = time.time()
        b = B.load(i)
        g = walk(b)
        w, rem, ell, kret, pin = g['w'], g['rem'], g['ell'], g['kret'], g['pin']
        fr = (w - 1) / w
        Mtot += g['m']
        # every group that can pass the standalone test at the most permissive arm (walk cost 0, s = 0)
        cand = np.flatnonzero((VV * rem * fr > 23.4 + KC * (w - 1)) & (ell >= 2))
        GG, RR, TT = materialise(b, g, cand)
        labels = {}
        for kind, pc in WALK_ARMS:
            wc = pc * (ell if kind == 'lf' else kret).astype(float)
            for s in S_ARMS:
                C0 = 23.4 + s * 3.34
                acc, nr, cov = greedy(b.n, cand, rem, fr, w, wc, GG, RR, VV, KC, C0, excl=pin)
                key = (kind, pc, s)
                labels[f'{kind}_{pc}_{s}'] = acc
                ng = len(acc)
                walk_ns = float(wc[acc].sum())
                copy_ns = KC * float((w[acc] - 1).sum())
                net = VV * nr - C0 * ng - walk_ns - copy_ns
                net_g4 = net - KC * ng  # the check's greedy4 bookkeeping charged KC*w per group
                t = tot.setdefault(key, np.zeros(8))
                t += [ng, nr, float(ell[acc].sum()), float(kret[acc].sum()), float(w[acc].sum()), net, net_g4,
                      int(pin.sum())]
        np.savez_compressed(f'{outdir}/blk{i:03d}.npz', idx=g['idx'], w=w, c=g['c'], ell=ell, rem=rem, kret=kret,
                            pin=pin, Frun=g['Frun'], Fin=g['Fin'], Flo=g['Flo'], cand=cand, GG=GG, RR=RR, TT=TT,
                            kat=g['kat'], nb_l=g['nb_l'], nb_r=g['nb_r'], p=b.p,
                            ln_land=np.where(g['Frun'] >= 0, g['ln'][np.maximum(g['Frun'], 0)].astype(np.int64), -1),
                            st_land=np.where(g['Frun'] >= 0, g['st'][np.maximum(g['Frun'], 0)], -1),
                            by_land=np.where(g['Frun'] >= 0, g['by'][np.maximum(g['Frun'], 0)].astype(np.int64), -1),
                            n=b.n, m=g['m'], nruns=len(g['st']),
                            **{f'acc_{k}': v for k, v in labels.items()})
        print(f"{i}\t{g['m']}\t{len(w)}\t{int((ell >= 2).sum())}\t{len(cand)}\t{len(GG)}\t{time.time() - t0:.1f}",
              flush=True)
    sc = M_X1 / Mtot
    print(f'\nblocks {ids} m_total {Mtot} scale_x233 {sc:.3f}')
    print('walk\tPC\ts\tgroups\tremoved_visits(fr)\tfrac_m\tsum_l\tsum_kret\tsum_w\tnet_8blk_ms\tnet_x233_ms\t'
          'net_x233_greedy4_bookkeeping\tpin_groups')
    for (kind, pc, s), t in tot.items():
        print(f'{kind}\t{pc}\t{s}\t{int(t[0])}\t{t[1]:.0f}\t{t[1] / Mtot:.4f}\t{int(t[2])}\t{int(t[3])}\t{int(t[4])}\t'
              f'{t[5] / 1e6:.3f}\t{t[5] * sc / 1e6:.2f}\t{t[6] * sc / 1e6:.2f}\t{int(t[7])}')


if __name__ == '__main__':
    main(sys.argv[1], [int(x) for x in sys.argv[2:]])
