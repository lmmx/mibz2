"""Charged budget for pass1-without-arena (x1 = Wikidata x1, 233 Open blocks; prices 10T unless noted).
Cited rows: map/prices.md s3 (stage table), s4 (i9 primitives; i9p = research/cost-map/results/i9-prices.json line),
s6 bulk-op VM prices with i9-10T/VM anchors (DERIVED). Counts: exact x1 where available (census-text A,
block-costs.tsv sums), else pooled per-strip ratios from out_8a.jsonl + out_8b.jsonl (16 fresh blocks)."""
X = dict(records=16_320_934, thin=14_386_587, thin1=10_851_740, thin2=3_534_847, thick=755_015, cont=1_179_332,
         strips=755_021, n=209_697_662, m=26_567_581, zero_bytes=7_814_601)
r = dict(fpieces=1.6846, lpieces=1.7240, merge=3.4086, tat=0.2762, ge127=0.2166, chunks=0.0564)   # agg_16.txt
P = dict(stage_pf=2.046, stage_floor10=1.065, thin=0.86, thick=12.1, zero=0.045, miss=3.65, chunk32=0.017,
         elim_floor10=7.79, cs_rank_vm=2.95, gap_abs_vm=3.62, filter_vm=2.74, anchor_rank=0.430, anchor_bulk=0.389)
uop = P['thin'] / 22                       # DERIVED: pass1_thin_run 0.86 ns over 22 uops/iter (docs/site/stages/pass-1.md)
ms = lambda cnt, ns: cnt * ns / 1e6
out = []
def row(k, v): out.append((k, v)); print(f"{k:70s} {v:8.2f}")
row('pass1 stage pf (2.046 ns x records; stale, plan.py:354)', ms(X['records'], P['stage_pf']))
row('pass1 stage 10T floor (1.065 ns x records)', ms(X['records'], P['stage_floor10']))
t, k, z = ms(X['thin'], P['thin']), ms(X['strips'], P['thick']), ms(X['zero_bytes'], P['zero'])
row('bottom-up: thin runs x pass1_thin_run 0.86', t)
row('bottom-up: strips x pass1_thick_strip 12.1 (residual, incl. merge + misses)', k)
row('bottom-up: zero-fill 7.81 MB x 0.045 (pass1_out_zero_byte, 10t_par_fused)', z)
row('bottom-up total (shipped Pass 1 = P8 contract)', t + k + z)
row('  unattributed vs stale stage (pricing inconsistency, not workload)', ms(X['records'], P['stage_pf']) - (t + k + z))
miss_model = X['strips'] * ((1 - r['tat']) + r['ge127'] + r['chunks'])
row('mispredicts modelled (thin->thick + merge exit + push_slow), M x1', miss_model / 1e6)
row('  priced at branch_miss 3.65 (inside pass1_thick_strip)', ms(miss_model, P['miss']))
row('  measured BrMiss/kB 6.44 -> ~1.35M x1, priced', ms(1.35e6, P['miss']))
row('arena-specific work inside Pass 1 (source audit)', 0.0)
# P8 delta inside Pass 1: one-sweep F-piece emission (~12 uops + 2 x 14 B stores per strip) + final gaps
fp_uops = ms(X['strips'], 12 * uop); fp_st = ms(X['strips'], 28 * P['chunk32']); fin = ms(256 * 233, 5 * uop)
row('one-sweep F-piece emission: uops (12/strip x 0.039 DERIVED)', fp_uops)
row('one-sweep F-piece emission: stores (28 B/strip x word_copy_chunk32 0.017)', fp_st)
row('one-sweep F-piece emission: final per-byte gaps (256 x 233)', fin)
row('one-sweep F-piece emission: total (additive upper)', fp_uops + fp_st + fin)
sw2 = ms(X['strips'], (P['cs_rank_vm'] + P['gap_abs_vm']) * P['anchor_rank'])
row('second sweep over strips only (counting_sort_strips_rank + gather_img_gaps_abs, VM x 0.430 DERIVED)', sw2)
row('principal P8 F-piece charge (0.755M x elim_construct 10T floor 7.79)', ms(X['strips'], P['elim_floor10']))
mrg = X['strips'] * r['merge']
row('move pointers by merge: steps M x1 (L-tiling + F-pieces)', mrg / 1e6)
row('  priced at filter_thin_runs 2.74 VM x 0.389 (DERIVED proxy)', ms(mrg, P['filter_vm'] * P['anchor_bulk']))
cells = X['n'] / 64; fpx = X['strips'] * r['fpieces']
row('directory idx>>6: cells M x1', cells / 1e6)
row('directory idx>>6: F-pieces M x1', fpx / 1e6)
dir_lo = ms(fpx, 10 * uop) + ms(cells * 2, P['chunk32'])
row('  branchless per-piece fill (10 uops/piece + 2 B/cell stores) DERIVED', dir_lo)
row('  branchy per-cell scan (0.3 miss/cell x 3.65) upper', ms(cells, 0.3 * P['miss']) + dir_lo)
lo_total = fp_uops + fin + dir_lo
hi_total = fp_uops + fp_st + fin + ms(mrg, P['filter_vm'] * P['anchor_bulk'])
row('P8 tables total (emission + pointers/directory) low', lo_total)
row('P8 tables total high', hi_total)
row('P8-side saving vs principal 5.88 ms charge, low', ms(X['strips'], P['elim_floor10']) - hi_total)
row('P8-side saving vs principal 5.88 ms charge, high', ms(X['strips'], P['elim_floor10']) - lo_total)
# generic headroom (NOT arena-attributable; screened families)
row('generic: thin path at 15 uops (vs 22) -> saving', t - ms(X['thin'], 15 * uop))
row('generic: thick at 1.0-1.8 miss + 25 uops + 1.56 cont x 4 uops -> saving low', k - ms(X['strips'], 1.8 * P['miss'] + 25 * uop + 1.56 * 4 * uop))
row('generic: thick ... saving high', k - ms(X['strips'], 1.0 * P['miss'] + 25 * uop + 1.56 * 4 * uop))
row('bar (8.05 ms pf)', 8.05)
