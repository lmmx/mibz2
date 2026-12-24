#!/usr/bin/env python3
"""s3: calibrate a line-count model against principal P10's cachegrind (I1/D1 32 KiB 8-way, LL 256 KiB 4-way;
`lane check CORPUS prb 12` = first 12 Open blocks 1 2 3 5 7 9 11 12 13 15 17 19):
  Open elimination + seal (finish_with, induced_out_scratch_flat): D1 262,422  L2 65,603
  simulate_prb:                                                     D1 186,119  L2 76,619
Model: L2 misses ~ lines of every table the stage touches once (compulsory, the tables are built by an earlier
stage and are larger than what survives in a 256 KiB 4-way L2 across stages) + lines of its write streams.
Open: arena 16 B x init_nodes (read+write), tape put_bytes (append + source reads ~ put_bytes), bands 16 B, inline16 16 B
slots, LONG spelling bytes. prb: Mv32 32 B x 1.065 x (strips+roots), word bytes (band_word_bytes), band records
5 x 4 B per band (P10: 5 pushes), path cache (small)."""
import csv, glob, json
ROOT = '/home/user/mibz2/research'
ids = [1, 2, 3, 5, 7, 9, 11, 12, 13, 15, 17, 19]
costs = {int(r['block']): r for r in csv.DictReader(open(f'{ROOT}/cost-map/results/block-costs.tsv'), delimiter='\t')}
tow = {}
for f in sorted(glob.glob(f'{ROOT}/inversion-discovery/rounds/R2/cut-orbit-bands/all233.*.jsonl')):
    for l in open(f):
        d = json.loads(l); tow[d['id']] = d
L = 64
tot = dict(o_arena=0, o_tape_w=0, o_tape_r=0, o_bands=0, o_inline=0, o_long=0, p_tab=0, p_words=0, p_rec=0, bands=0, lookups=0)
for b in ids:
    c = {k: int(float(v)) for k, v in costs[b].items()}; t = tow[b]
    tot['o_arena'] += 16 * (c['init_nodes'] + 1) / L
    tot['o_tape_w'] += c['put_bytes'] / L
    tot['o_tape_r'] += c['put_bytes'] / L          # each put reads two source words; upper bound = put bytes
    tot['o_bands'] += 16 * c['bands'] / L
    tot['o_inline'] += 16 * c['bands_short'] / L
    tot['o_long'] += t['band_word_bytes_long'] / L
    tot['p_tab'] += 32 * 1.065 * (t['n_strips'] + t['n_roots']) / L
    tot['p_words'] += t['band_word_bytes'] / L
    tot['p_rec'] += 5 * 4 * c['bands'] / L
    tot['bands'] += c['bands']; tot['lookups'] += t['band_word_bytes']
open_lo = tot['o_arena'] + tot['o_tape_w'] + tot['o_bands'] + tot['o_inline'] + tot['o_long']
open_hi = open_lo + tot['o_tape_r']
prb = tot['p_tab'] + tot['p_words'] + tot['p_rec']
for k, v in tot.items():
    print(f'{k:10s} {v:12,.0f}')
print(f'model Open elim+seal lines: {open_lo:,.0f} (tape reads hot) .. {open_hi:,.0f} (tape reads cold); cachegrind 65,603')
print(f'model prb lines: {prb:,.0f} (table {tot["p_tab"]:,.0f} + words {tot["p_words"]:,.0f} + records {tot["p_rec"]:,.0f}); cachegrind 76,619')
print(f'prb random-read share (table lines / model): {tot["p_tab"]/prb:.3f}; excess over model: {76619 - prb:,.0f}')
print(f'Open stream share (tape w + bands + inline + long) / model_lo: {(open_lo - tot["o_arena"])/open_lo:.3f}')
print(f'per band: prb L2 misses {76619/tot["bands"]:.2f}, Open {65603/tot["bands"]:.2f}; per lookup prb {76619/tot["lookups"]:.3f}')
