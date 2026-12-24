"""Model (ii) fully charged. P8 builds Open's bands; a set S of thin runs is removed afterwards by ONE batched
band-table surgery (exact final diff vs Open's table). Selection variants per class C (run-local rule):
  rule      : S = C (no evaluation)
  rule+eval : S = members of C whose exact single-run marginal (on Open's table) is < 0, removed at once
Charges (ns, 10T unless noted; see the result file for citations):
  saving    VISIT*d_m + SP_L*d_long + WI_B*d_bands            (arsim, prices.md s3 stage shares)
  surgery   REC*created + WCOPY*new_words + WBYTE*new_word_bytes + ISECT*|S|   (one I-side run-vs-band
            intersection per removed run, lower bound)
  eval      ISECT*|C|  (one intersection per evaluated candidate, lower bound; shared with surgery -> |S| not
            charged twice in rule+eval)
  rule      CMP*thin_runs (+ 2*GAP*thin_runs if the rule reads the F-image ends)
Usage: python3 contract3.py ID [ID ...]"""
import sys, json, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S
from greedy_feats import run_feats
from contract2 import diff_counts

ISECT = 7.4      # interval_isect (thin run vs band) 10T, i9p:5089 (M, VM-derived)
CMP = 0.282      # cmp32_avx2 per run, i9 1T catalogue (prices.md s5) -- optimistic for 10T
GAP = 0.747      # p1_gap_ref per run, i9 1T catalogue (prices.md s5) -- one F-image end lookup, optimistic


def classes(c, f):
    w = c.ln
    thin = w <= 16
    imgthin = ~(f['img_thick_lo'] & f['img_thick_hi'])
    iso, edge = f['iso'], f['edge']
    out = {}
    for k in (5, 9, 13):
        out[f'w>={k}'] = (thin & (w >= k), False)
        out[f'w>={k}&imgthin'] = (thin & (w >= k) & imgthin, True)
        out[f'w>={k}&(iso|edge)'] = (thin & (w >= k) & (iso | edge), False)
    out['w>=2'] = (thin & (w >= 2), False)
    return out


def main(ids):
    acc = {}
    msum = 0
    for i in ids:
        t0 = time.time()
        c = S.Ctx(i)
        f = run_feats(c)
        R = c.open_mask()
        A0 = S.analyse(c, R, detail=True)
        msum += A0['m']
        mg = S.marginals(c, R)
        pr = S.price_contract(mg)
        thin_runs = int((c.ln <= 16).sum())
        for name, (C, uses_img) in classes(c, f).items():
            C = C & mg['ok']
            rule_cost = thin_runs * (CMP + (2 * GAP if uses_img else 0.0))
            for mode in ('rule', 'rule+eval'):
                Ssel = C if mode == 'rule' else (C & (pr < 0))
                keep = (c.ln <= 16) & ~Ssel
                A1 = S.analyse(c, c.mask_from_runs(keep), detail=True)
                cr, nw, nb = diff_counts(c, A0, A1)
                d = dict(d_m=A1['m'] - A0['m'], d_long=A1['long_visits'] - A0['long_visits'], d_bands=A1['bands'] - A0['bands'],
                         created=cr, new_words=nw, new_word_bytes=nb)
                saving = S.VISIT * d['d_m'] + S.SP_L * d['d_long'] + S.WI_B * d['d_bands']
                surgery = S.REC * cr + S.WCOPY * nw + S.WBYTE * nb
                isect = ISECT * (int(Ssel.sum()) if mode == 'rule' else int(C.sum()))
                t = acc.setdefault((name, mode), dict(saving=0.0, surgery=0.0, isect=0.0, rule=0.0, runs=0, cls=0, d_m=0))
                t['saving'] += saving; t['surgery'] += surgery; t['isect'] += isect; t['rule'] += rule_cost
                t['runs'] += int(Ssel.sum()); t['cls'] += int(C.sum()); t['d_m'] += d['d_m']
        print(f'# {i} {time.time()-t0:.1f}s', file=sys.stderr, flush=True)
    sc = 26567581 / msum
    print(f'# blocks {ids} m={msum} x1 scale {sc:.3f}; x1 ms columns; net = saving + surgery + isect + rule (negative = gain)')
    print(f"{'class':22s} {'mode':10s} {'cls':>6s} {'runs':>6s} {'d_m%':>6s} {'saving':>7s} {'surgery':>7s} {'isect':>7s} {'rule':>6s} {'net':>7s} {'net_no_isect':>12s}")
    rows = []
    for (name, mode), t in acc.items():
        net = t['saving'] + t['surgery'] + t['isect'] + t['rule']
        rows.append((net, name, mode, t))
    for net, name, mode, t in sorted(rows, key=lambda r: r[0]):
        print(f"{name:22s} {mode:10s} {t['cls']:6d} {t['runs']:6d} {100*t['d_m']/msum:6.2f} {t['saving']*sc/1e6:7.2f} {t['surgery']*sc/1e6:7.2f} "
              f"{t['isect']*sc/1e6:7.2f} {t['rule']*sc/1e6:6.2f} {net*sc/1e6:7.2f} {(net - t['isect'])*sc/1e6:12.2f}")


if __name__ == '__main__':
    main([int(x) for x in sys.argv[1:]])
