"""Aggregate qfa_*.jsonl (consumer A) and qfb_*.jsonl (consumer B); pooled ratios and x1 scalings.
x1 totals (233 Open blocks): thin runs 14,386,587; bands 827,858; m 26,567,581; maximal runs r 15,141,602;
records 16,320,934 (map/prices.md s1, census-tour 1)."""
import sys, json, csv, glob
import numpy as np

X1 = dict(thin=14_386_587, bands=827_858, m=26_567_581, r=15_141_602, records=16_320_934, blocks=233)
D = '/home/user/mibz2/research/inversion-discovery/rounds/R5/qfree-consumer/'
A = [json.loads(l) for f in sorted(glob.glob(D + 'qfa_8*.jsonl')) for l in open(f)]
Bq = {o['block']: o for o in (json.loads(l) for f in sorted(glob.glob(D + 'qfb_8*.jsonl')) for l in open(f))}
S = lambda k, xs=A: sum(o[k] for o in xs)
print(f'blocks ({len(A)}):', [o['block'] for o in A])
print('== exactness (A)')
print(' bands == Open on all:', all(o['bands'] == o['bands_open'] and o['bands_short'] == o['bands_short_open']
                                     and o['bands_long'] == o['bands_long_open'] and o['m'] == o['m_open'] for o in A))
print(' 1b law (links[G^-1(I(x))] = D(x)) on all rows:', all(o['law_ok'] for o in A),
      '; G^-1 one translation per band:', all(o['band_translation_ok'] for o in A))
te, seg, st, bands, m = S('thin_entries'), S('segments'), S('straddles'), S('bands'), S('m')
print('== counts (A), pooled; x1 = ratio x x1 unit')
def row(name, v, unit):
    print(f' {name:44s} {v:>12,}  per {unit}: {v / {"thin": te, "bands": bands, "m": m}[unit]:.5f}  x1 ~ {v / {"thin": te, "bands": bands, "m": m}[unit] * X1[unit]:>14,.0f}')
row('thin entries (thin runs + split primary)', te, 'thin')
print(f' {"thin runs":44s} {S("thin_runs"):>12,}')
row('straddles (band start inside a thin entry)', st, 'thin')
row('thin entries straddling', S('entries_straddling'), 'thin')
row('store segments = entries + straddles', seg, 'thin')
row('segments blind-16-safe (>=16 left in band)', S('seg_blind16_safe'), 'thin')
row('segments band-final (= bands)', S('seg_band_final'), 'bands')
row('segments blind-8-safe (w<=8, >=8 left)', S('seg_blind8_safe'), 'thin')
row('bands', bands, 'bands')
row('band transitions inside a bucket', S('transitions'), 'bands')
row('  D-contiguous transitions', S('transitions_contig'), 'bands')
row('  D-contiguous literal-literal', S('transitions_contig_lit'), 'bands')
row('band runs (maximal D-contiguous segments)', S('band_runs'), 'bands')
print(f' rows per segment {S("seg_rows") / seg:.3f}; rows per band {m / bands:.2f}; rows per band run {m / S("band_runs"):.2f}')
h = np.sum([o['seg_per_band_run_hist'] for o in A], 0)
tot = h.sum()
print(' thin segments per band run: 1: %.3f  2: %.3f  3-4: %.3f  5-8: %.3f  9-16: %.3f  >16: %.3f  (mean %.2f)' % (
    h[1] / tot, h[2] / tot, h[3:5].sum() / tot, h[5:9].sum() / tot, h[9:17].sum() / tot, h[17:].sum() / tot,
    seg / tot))
q = np.array([o['band_run_rows_q'] for o in A]); print(' band-run rows p10/p50/p90/p99 (median over blocks):', np.median(q, 0).tolist())
rpb = np.sum([o['band_runs_per_byte'] for o in A], 0); bpb = np.sum([o['bands_per_byte'] for o in A], 0)
print(' bytes with >=1 band run (per block, mean): %.1f ; max band runs of one byte in a block (mean/max): %.1f / %d' % (
    np.mean([o['bytes_with_runs'] for o in A]), np.mean([o['max_runs_one_byte'] for o in A]), max(o['max_runs_one_byte'] for o in A)))
order = np.argsort(-rpb)[:12]
print(' top bytes by band runs (pooled 16 blocks): byte:runs/bands', ' '.join(f'{int(c)}:{int(rpb[c])}/{int(bpb[c])}' for c in order))
print(' band runs per byte, pooled distribution over active (block,byte): ', end='')
pb = np.concatenate([np.array(o['band_runs_per_byte'])[np.array(o['band_runs_per_byte']) > 0] for o in A])
print('n=%d mean %.1f p50 %d p90 %d p99 %d max %d' % (len(pb), pb.mean(), np.median(pb), np.percentile(pb, 90), np.percentile(pb, 99), pb.max()))
print(' LRU link-write line misses (pooled): L2 256K/4w open %d vs 1b %d (links lines %d); L1 32K/8w open %d vs 1b %d' % (
    S('l2miss_linksonly_open'), S('l2miss_linksonly_1b'), S('lines_links'), S('l1miss_linksonly_open'), S('l1miss_linksonly_1b')))
print('   with aux streams (Open: band recs + Q reads; 1b: records + band recs): L2 open %d vs 1b %d; L1 open %d vs 1b %d' % (
    S('l2miss_open'), S('l2miss_1b'), S('l1miss_open'), S('l1miss_1b')))
print('   link line touches open %d vs 1b %d' % (S('link_line_touches_open'), S('link_line_touches_1b')))

print('== counts (B), pooled')
Bl = [Bq[o['block']] for o in A]
SB = lambda k: sum(o[k] for o in Bl)
print(' f_k == lf[pos_k] and literal law asserted in qfb.py on all; nonlit bands in one thick first piece:',
      all(o['nonlit_bands_in_one_first_piece'] and o['nonlit_first_piece_thick'] for o in Bl),
      '; literal bands spanning >1 thin image:', SB('lit_bands_multi_piece'))
rp = SB('r_pieces'); rr = SB('r_runs')
print(f' r pieces {rp:,} (runs {rr:,}); thin {SB("thin_pieces"):,} thick {SB("thick_pieces"):,}')
print(f' balanced (all images, P9.3 rule) {SB("bal_all_pieces"):,} = {SB("bal_all_pieces") / rp:.4f} r, rounds mean {np.mean([o["bal_all_rounds"] for o in Bl]):.1f} max {max(o["bal_all_rounds"] for o in Bl)}')
print(f' balanced (thin images only)      {SB("bal_thin_pieces"):,} = {SB("bal_thin_pieces") / rp:.4f} r, rounds mean {np.mean([o["bal_thin_rounds"] for o in Bl]):.1f}')
hT = np.sum([o['img_interior_hist_thin'] for o in Bl], 0); hK = np.sum([o['img_interior_hist_thick'] for o in Bl], 0)
print(' thin images: interior F starts 0: %.4f  1: %.4f  2-3: %.4f  >=4: %.4f' % (hT[0] / hT.sum(), hT[1] / hT.sum(), hT[2:4].sum() / hT.sum(), hT[4:].sum() / hT.sum()))
print(' thick images: interior F starts 0: %.4f  1-3: %.4f  >=4: %.4f  mean %.2f' % (hK[0] / hK.sum(), hK[1:4].sum() / hK.sum(), hK[4:].sum() / hK.sum(),
      np.average([o['img_interior_mean_thick'] for o in Bl], weights=[o['thick_pieces'] for o in Bl])))
mm = SB('m'); lv = SB('literal_visits'); nlv = SB('nonlit_visits')
print(f' visits m {mm:,}: literal {lv:,} ({lv / mm:.4f}), non-literal {nlv:,} ({nlv / mm:.4f})')
tp = np.sum([o['thick_piece_band_hist'] for o in Bl], 0)
print(' thick pieces by #non-literal bands: 0: %.4f 1: %.4f 2: %.4f 3-15: %.4f >=16: %.4f' % (tp[0] / tp.sum(), tp[1] / tp.sum(), tp[2] / tp.sum(), tp[3:16].sum() / tp.sum(), tp[16:].sum() / tp.sum()))
vb = np.sum([o['nonlit_visits_by_piece_bands'] for o in Bl], 0)
print(' non-literal visits whose first piece holds 1 band: %.4f, 2-3: %.4f, 4-15: %.4f, >=16 bands: %.4f' % (vb[1] / vb.sum(), vb[2:4].sum() / vb.sum(), vb[4:16].sum() / vb.sum(), vb[16:].sum() / vb.sum()))
ti = np.sum([o['band_term_interior_hist'] for o in Bl], 0)
print(' B1 band terminal intervals: interior starts 0: %.4f 1-3: %.4f >=4: %.4f' % (ti[0] / ti.sum(), ti[1:4].sum() / ti.sum(), ti[4:].sum() / ti.sum()))
e2 = SB('B2_entries'); e2m = SB('B2min_entries'); e2b = SB('B2_bal_entries')
print(f' B2 entries {e2:,} (literal {SB("B2_entries_lit"):,}, non-literal {SB("B2_entries_nonlit"):,}); minimal translation+word pieces {e2m:,}; balanced {e2b:,} ({e2b / e2:.4f})')
print(' B2 entries == (A) store segments per block:', all(Bq[o['block']]['B2_entries'] == o['segments'] for o in A))
print(f' B2 entries per thin run {e2 / te:.5f} -> x1 ~ {e2 / te * X1["thin"]:,.0f}; balanced x1 ~ {e2b / te * X1["thin"]:,.0f}; per m {e2b / mm:.4f}')
wsh = np.sum([o['B2_window_steps_hist'] for o in Bl], 0); print(' B2 window steps after balancing (0,1,2,3):', (wsh / wsh.sum()).round(4).tolist())
print('== table bytes per block (KB = 1000 B)')
print(' block      m  links  B2@12  B2@16  B1@12  P8tab@12   B2/links')
for o in Bl:
    print(f' {o["block"]:5d} {o["m"]:7,} {o["links_bytes_open"] / 1e3:6.0f} {o["B2_bytes_12"] / 1e3:6.0f} {o["B2_bytes_16"] / 1e3:6.0f} {o["B1_bytes_12"] / 1e3:6.0f} {o["P8_table_bytes_12"] / 1e3:8.0f}   {o["B2_bytes_12"] / o["links_bytes_open"]:.3f}')
rat8 = SB('B2_bytes_8') / SB('links_bytes_open'); rat12 = SB('B2_bytes_12') / SB('links_bytes_open'); rat16 = SB('B2_bytes_16') / SB('links_bytes_open')

# all 233 blocks: links bytes from block-costs m; B2 scaled by pooled ratio
ms = []
with open('/home/user/mibz2/research/cost-map/results/block-costs.tsv') as f:
    for r in csv.DictReader(f, delimiter='\t'):
        if r['is_open'] == '1':
            ms.append(int(r['m']))
ms = np.array(ms)
lk = 4 * ms
print(f' 233 Open blocks: links per block mean {lk.mean() / 1e3:.0f} KB, p50 {np.median(lk) / 1e3:.0f}, p90 {np.percentile(lk, 90) / 1e3:.0f}, max {lk.max() / 1e3:.0f};'
      f' B2@12 est mean {rat12 * lk.mean() / 1e3:.0f} KB, max {rat12 * lk.max() / 1e3:.0f}; B2@16 mean {rat16 * lk.mean() / 1e3:.0f}')
print(f' 10 threads: links mean {10 * lk.mean() / 2**20:.2f} MiB (max-block x10 {10 * lk.max() / 2**20:.2f}); B2@12 {10 * rat12 * lk.mean() / 2**20:.2f} MiB ({10 * rat12 * lk.max() / 2**20:.2f}); B2@16 {10 * rat16 * lk.mean() / 2**20:.2f} MiB; L3 20 MiB, L2 256 KiB per core')
rat32 = SB('B2_bytes_32') / SB('links_bytes_open')
print(f' pooled B2/links bytes: {rat8:.3f} (8 B packed) / {rat12:.3f} (12 B) / {rat16:.3f} (16 B) / {rat32:.3f} (32 B window-inlined)')
print(f' 10 threads B2@32 inlined: {10 * rat32 * lk.mean() / 2**20:.2f} MiB (mean blocks), {10 * rat32 * lk.max() / 2**20:.2f} MiB (max block); B2@8 {10 * rat8 * lk.mean() / 2**20:.2f} MiB')
print('== chase LRU (tour order, table accesses only)')
for key in ('open', 'B2_8', 'B2_12', 'B2_16', 'B2_32inl', 'B1_12'):
    l2 = sum(o['lru'][key]['l2'] for o in Bl); l1 = sum(o['lru'][key]['l1'] for o in Bl); t = sum(o['lru'][key]['touches'] for o in Bl)
    print(f' {key:6s} touches/visit {t / mm:.3f}  L1 miss/visit {l1 / mm:.4f}  L2 miss/visit {l2 / mm:.4f}')
