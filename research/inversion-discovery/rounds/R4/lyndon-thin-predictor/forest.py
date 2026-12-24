"""R4 lyndon-thin-predictor, step 7 (ANALYSIS ONLY): cost bound for the forest variant in band space.

Changed premise examined: instead of predicting from Pass-1 features, compute the selection after seal from Open's
bands. Every gated thin run R finds its predecessor band by an I-order merge of thin runs against sealed bands
(map/prices.md s5 cmp32_avx2 0.282 ns per item, the cheapest per-run catalogue price; bands charged too), and,
if its rows co-travel to a retained landing (kret >= 1), the landing run by a D->run lookup (2.85 ns, P9.3 realised
AVX2 interval event) and one forest-DP read of the landing run's chain value (>= one realised event, 2.85 ns; the
DP order and the partial-landing continuations are FREE, a favourable CONDITIONAL allowance).  Selected groups are
then walked and excised exactly as in the oracle (their oracle contribution, union-aware, is credited in full).
UB_F(Wset) = sum_{g in O, w_g in Wset} contrib_g - sum_{g gated} (0.282 + [kret_g >= 1] * 5.7) - 0.282 * bands
             - GATE_NS * thin runs.
Prints per-w sums so fit and held-out sets (<= 8 blocks per run) can be combined.
usage: python3 forest.py NPZDIR id...
"""
import sys
import csv
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from bound import prep, GATE_NS  # noqa: E402

MERGE, LOOK = 0.282, 2.85
COSTS = '/home/user/mibz2/research/cost-map/results/block-costs.tsv'


def main(d, ids):
    bands = {int(r['block']): int(r['bands']) for r in csv.DictReader(open(COSTS), delimiter='\t')}
    V = np.zeros(17)
    C = np.zeros(17)
    N = np.zeros(17)
    NO = np.zeros(17)
    m = 0
    nb = 0
    nthin = 0
    for i in ids:
        z = prep(d, i)
        m += int(z['m'])
        nb += bands[i]
        nthin += len(z['w'])
        cv = z['contrib']['bs5.7']
        w = z['w']
        gated = ~z['pin']
        cost = MERGE + (z['kret'] >= 1) * 2 * LOOK
        for wv in range(2, 17):
            k = (w == wv) & gated
            V[wv] += cv[k].sum()
            C[wv] += cost[k].sum()
            N[wv] += k.sum()
            NO[wv] += (cv[k] > 0).sum()
    print(f'blocks {ids}: m {m}, bands {nb}, thin runs {nthin}')
    print('w\tgroups\toracle_groups\toracle_value_ns\tforest_cost_ns')
    for wv in range(2, 17):
        print(f'{wv}\t{int(N[wv])}\t{int(NO[wv])}\t{V[wv]:.0f}\t{C[wv]:.0f}')
    print(f'fixed\t-\t-\t-\t{MERGE * nb + GATE_NS * nthin:.0f}')


if __name__ == '__main__':
    main(sys.argv[1], [int(x) for x in sys.argv[2:]])
