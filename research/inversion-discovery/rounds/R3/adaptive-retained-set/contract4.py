"""Post-seal band contraction (model ii), fully charged, for WIDTH rules S = {thin runs with K <= w <= 16, not p's
run}. Open (or P8) builds its LIMIT-16 band table unchanged; one batched surgery turns it into the exact
first-return table of R' = R minus S (composition of translations + word concatenation). Exact final diff vs
Open's table, plus the exact composition work:
  links  = sum over new-word bands of (# removed R-rows strictly inside the band's new return word)
         = number of (piece, band) compositions (one D-side lookup + interval intersection each).
Charges (ns, 10T; citations in the result file):
  saving : VISIT*d_m + SP_L*d_long + WI_B*d_bands
  probe  : PROBE*bands0           (affected test of every Open band: one L2 bitmap probe of its I-range)
  links  : ISECT*links            (interval_isect per composition)
  trim   : CMP*|S|                (drop S's rows from D-domains, sequential)
  records: REC*created
  words  : base  WCOPY*new_words + WBYTE*bytes
           cons  PUT_IN*(new words <= 16 B) + PUT_COLD*(new words > 16 B) + WBYTE*bytes
  rule   : CMP*thin_runs (standalone pass) -- 0 if fused into pass 1's existing thin test (allowance F)
Usage: python3 contract4.py ID [ID ...]"""
import sys, json, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S

ISECT = 7.4      # interval_isect (thin run vs band) 10T, i9p:5089 (M, VM-derived)
PROBE = 1.33     # rand_hop_mlp_open_l2 10T, i9p:4961 (H)
CMP = 0.282      # cmp32_avx2 per run (i9 1T catalogue, prices.md s5)
PUT_IN = 5.55    # put_inline_le16 10T, i9p:5033-5047
PUT_COLD = 13.8  # put_cold_gt16 10T, i9p:5033-5047


def final_counts(c, A0, R2):
    A2 = S.analyse(c, R2, detail=True)
    n = c.n
    ell0 = np.full(n, -1, np.int64); ell0[A0['_rows']] = A0['_ell']
    bs0 = np.zeros(n, bool); bs0[A0['_rows'][A0['_bs']]] = True
    s = A2['_rows'][A2['_bs']]
    l = A2['_ell'][A2['_bs']]
    cw = l != ell0[s]
    cr = (~bs0[s]) | cw
    # links: removed R-rows strictly inside each new word (time interval (t, t+l))
    R0t = np.zeros(2 * n, np.int64)
    tR = c.sa[A0['_rows']]
    R0t[tR] = 1; R0t[tR + n] = 1
    PR = np.concatenate(([0], np.cumsum(R0t)))
    ts = c.sa[s[cw]]
    links = PR[ts + l[cw]] - PR[ts + 1]
    return A2, dict(created=int(cr.sum()), new_words=int(cw.sum()), nw_short=int((l[cw] <= 16).sum()),
                    nw_long=int((l[cw] > 16).sum()), new_word_bytes=int(l[cw].sum()), links=int(links.sum()),
                    max_links=int(links.max()) if len(links) else 0)


def main(ids):
    tot = {}
    msum = 0
    bands_sum = 0
    thin_sum = 0
    for i in ids:
        t0 = time.time()
        c = S.Ctx(i)
        R = c.open_mask()
        A0 = S.analyse(c, R, detail=True)
        msum += A0['m']; bands_sum += A0['bands']
        thin = c.ln <= 16
        thin_sum += int(thin.sum())
        for K in list(range(2, 17)) + [99]:
            Ssel = thin & (c.ln >= K)
            Ssel[c.prun] = False
            keep = thin & ~Ssel
            A2, q = final_counts(c, A0, c.mask_from_runs(keep))
            d = dict(d_m=A2['m'] - A0['m'], d_long=A2['long_visits'] - A0['long_visits'], d_bands=A2['bands'] - A0['bands'],
                     S_runs=int(Ssel.sum()), bands0=int(A0['bands']), thin_runs=int(thin.sum()), **q)
            t = tot.setdefault(K, {})
            for k, v in d.items():
                t[k] = t.get(k, 0) + v
            print(json.dumps(dict(block=i, K=K, **d)), flush=True)
        print(f'# {i} {time.time()-t0:.1f}s', file=sys.stderr, flush=True)
    sc = 26567581 / msum
    print(f'# TOTAL blocks {ids} m={msum} bands0={bands_sum} thin_runs={thin_sum} x1 scale {sc:.3f}')
    print('# x1 ms: K | S runs | d_m% | saving | probe | links | trim | records | words(base/cons) | rule | net base | net base, rule fused | net cons | links/new_word | max_links')
    for K, t in tot.items():
        saving = S.VISIT * t['d_m'] + S.SP_L * t['d_long'] + S.WI_B * t['d_bands']
        probe = PROBE * t['bands0']
        links = ISECT * t['links']
        trim = CMP * t['S_runs']
        rec = S.REC * t['created']
        wb = S.WCOPY * t['new_words'] + S.WBYTE * t['new_word_bytes']
        wc = PUT_IN * t['nw_short'] + PUT_COLD * t['nw_long'] + S.WBYTE * t['new_word_bytes']
        rule = CMP * t['thin_runs']
        nb = saving + probe + links + trim + rec + wb + rule
        nc = saving + probe + links + trim + rec + wc + rule
        f = lambda x: round(x * sc / 1e6, 2)
        print(json.dumps(dict(K=K, S_runs=t['S_runs'], dm_pct=round(100 * t['d_m'] / msum, 2), saving=f(saving), probe=f(probe), links=f(links),
                              trim=f(trim), records=f(rec), words_base=f(wb), words_cons=f(wc), rule=f(rule), net_base=f(nb),
                              net_base_fused=f(nb - rule), net_cons=f(nc), d_long=t['d_long'], d_bands=t['d_bands'], created=t['created'],
                              new_words=t['new_words'], links_per_word=round(t['links'] / max(1, t['new_words']), 2), max_links=t['max_links'])))


if __name__ == '__main__':
    main([int(x) for x in sys.argv[1:]])
