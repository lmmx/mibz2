#!/usr/bin/env python3
"""Charged budget for the cut-orbit tower body (Strips -> Bands), x1 pf, from all233-totals.json.
Prices: map/prices.md section 4 (10T column; i9p rows cited inline), section 3 stage table, section 5 catalogue.
Three tiers: A = P8 convention (one hop per step; table at strip floor; finish at seal floor), for like-for-like
with principal P8; B = charged (every op, cheapest justified primitive, allowances A1-A4 labelled);
C = conservative (single-lane dependent hops, VM-derived interval_isect merge, arena + seal stage prices)."""
import json
t = json.load(open('/home/user/mibz2/research/inversion-discovery/rounds/R2/cut-orbit-bands/all233-totals.json'))
P = dict(mlp_l2=1.33, mlp_l1=0.67, hop_l2=3.91, hop_l1=1.024, miss=3.65, rdx4=2.9, rdx8=4.1, isect=7.4,
         le16=0.52, le64=1.02, chunkB=0.017, crcB=0.0624, chase=1.433, mlp_l3=4.45,
         strip_floor=7.79, step_floor=5.33, band_floor=5.92, arena_pf=8.82, elim_pf=29.35, seal_pf=9.67)
ms = lambda cnt, ns: cnt * ns / 1e6
S, C, G, B = t['n_strips'], t['n_comp'], t['n_roots'], t['bands']
Pc, F = t['pieces'], t['floors']
Sn = t['searches'] - G
J = t['jumps']
E = G + Sn + J
overlay = t['strip_span_sum'] + t['root_overlaps']
extra_children = t['overlaps_multi'] - t['multi']
p8_steps = t['band_word_bytes'] - B
out = []
def row(tier, item, cnt, ns, src):
    v = ms(cnt, ns); out.append((tier, item, cnt, ns, v, src)); return v
# ---- Tier A (P8 convention)
A = row('A', 'piece events (one L2 MLP hop each)', Pc, P['mlp_l2'], 'rand_hop_mlp_open_l2 10T i9p:4961')
A += row('A', 'strip table (strip construction floor)', S, P['strip_floor'], 'elim_construct floor 10T, prices.md s3')
A += row('A', 'band finish (seal floor)', B, P['band_floor'], 'elim_seal floor 10T, prices.md s3')
A_chase = A - ms(Pc, P['mlp_l2']) + ms(Pc, P['chase'])
P8_A = ms(p8_steps, P['mlp_l2']) + ms(S, P['strip_floor']) + ms(B, P['band_floor'])
P8_A_chase = ms(p8_steps, P['chase']) + ms(S, P['strip_floor']) + ms(B, P['band_floor'])
# ---- Tier B (charged)
sB = row('B', 'setup: strips bucketed by byte (F order of images)', S, P['rdx8'], 'radix_pass_8b 10T i9p:5111-5118')
sB += row('B', 'setup: component records, row order, D-starts', C, P['le16'], 'word_copy_le16 10T i9p:4975 [A5]')
sB += row('B', 'setup: overlay merge images+roots vs components', overlay, P['rdx4'], 'radix_pass_4b 10T i9p:5111-5118 [A2]')
sB += row('B', 'setup: nested-chain compression (memo hop)', t['strips_nested'], P['hop_l2'], 'rand_hop_l2_128k 10T i9p:4912')
sB += row('B', 'setup: chain strings (<= 42 B each)', t['strips_nested'], P['le64'], 'word_copy_le64_avx2 10T i9p:4996-5004')
wB = row('B', 'walk: compressed events (roots+searches+jumps)', E, P['mlp_l2'], 'rand_hop_mlp_open_l2 10T i9p:4961 [A1]')
wB += row('B', 'walk: chain-string pushes', J, P['le16'], 'word_copy_le16 10T i9p:4975')
wB += row('B', 'walk: 16-ary SIMD image search steps', t['search_log16_sum'], P['mlp_l1'], 'rand_hop_mlp_open_l1 10T i9p:4954 [A3]')
wB += row('B', 'walk: extra split children (stack)', extra_children, P['mlp_l1'], 'rand_hop_mlp_open_l1 10T i9p:4954')
mis = B + t['multi'] + t['search_span_gt16']
wB += row('B', 'walk: mispredicts (band ends + splits + span>16)', mis, P['miss'], 'branch_miss 10T i9p:5146 [A4]')
bB = row('B', 'bands: records in I order', B, P['le16'], 'word_copy_le16 10T i9p:4975')
bB += row('B', 'bands: inline16 words', t['bands_short'], P['le16'], 'word_copy_le16 10T i9p:4975')
bB += row('B', 'bands: LONG word hash bytes', t['band_word_bytes_long'], P['crcB'], 'crc_pclmul 1T only, prices.md s5 [A6]')
bB += row('B', 'bands: LONG 1024-entry probe', t['bands_long'], P['mlp_l1'], 'rand_hop_mlp_open_l1 10T i9p:4954')
bB += row('B', 'bands: LONG compare/copy bytes', t['band_word_bytes_long'], P['chunkB'], 'word_copy_chunk32_byte 10T i9p:4989')
TB = sB + wB + bB
TB_binary = TB - ms(t['search_log16_sum'], P['mlp_l1']) + ms(t['search_log2_sum'], P['mlp_l1'])
TB_isect = TB - ms(overlay, P['rdx4']) + ms(overlay, P['isect'])
TB_l3 = TB - ms(E, P['mlp_l2']) + ms(E, P['mlp_l3'])
# ---- Tier C (conservative)
cC = row('C', 'setup: arena-equivalent (stage price)', 1, P['arena_pf'] * 1e6, 'elim_construct stage pf, prices.md s3')
cC += row('C', 'setup: overlay merge at interval_isect', overlay, P['isect'], 'interval_isect 10T i9p:5089 (VM-derived)')
cC += row('C', 'setup: nested-chain compression', t['strips_nested'], P['hop_l2'] + P['le64'], 'i9p:4912 + i9p:4996-5004')
cC += row('C', 'walk: compressed events, single-lane dependent', E, P['hop_l2'], 'rand_hop_l2_128k 10T i9p:4912')
cC += row('C', 'walk: chain-string pushes', J, P['le16'], 'i9p:4975')
cC += row('C', 'walk: binary search steps, dependent L1', t['search_log2_sum'], P['hop_l1'], 'rand_hop_l1_32k 10T i9p:4905')
misC = E + B + t['multi']
cC += row('C', 'walk: one mispredict per event + band + split', misC, P['miss'], 'branch_miss 10T i9p:5146')
cC += row('C', 'bands: seal (stage price)', 1, P['seal_pf'] * 1e6, 'elim_seal stage pf, prices.md s3')
open_floor = ms(S, P['strip_floor']) + ms(t['costmap_steps'], P['step_floor']) + ms(B, P['band_floor'])
for r in out:
    print(f'{r[0]}\t{r[1]}\t{r[2]:,}\t{r[3]:g}\t{r[4]:.2f}\t{r[5]}')
print()
print(f'Tier A (P8 convention) tower: {A:.2f} ms (with chase 1.433: {A_chase:.2f}); P8 same convention, exact x1 steps {p8_steps:,}: {P8_A:.2f} ({P8_A_chase:.2f})')
print(f'Tier B charged: setup {sB:.2f} + walk {wB:.2f} + bands {bB:.2f} = {TB:.2f} ms; binary search instead of 16-ary: {TB_binary:.2f}; merge at interval_isect: {TB_isect:.2f}; walk tables in L3: {TB_l3:.2f}')
print(f'Tier C conservative: {cC:.2f} ms')
print(f'Budget Strips->Bands pf 39.79 (direct 42.67); replaced 47.84; Open at floors (strips 7.79, steps 5.33, bands 5.92): {open_floor:.2f}')
allow_walk = 39.79 - sB - bB
print(f'Walk allowance inside the budget: {allow_walk:.2f} ms = {allow_walk*1e6/E:.2f} ns per compressed event = {allow_walk*1e6/Pc:.2f} ns per piece')
print(f'Counts: pieces {Pc:,} floors {F:,} events {E:,} (roots {G:,} searches {Sn:,} jumps {J:,}) overlay {overlay:,} mispredicts B {mis:,} C {misC:,}')
print(f'Ratios: floors/steps {F/t["costmap_steps"]:.3f}, pieces/steps {Pc/t["costmap_steps"]:.3f}, events/steps {E/t["costmap_steps"]:.3f}, floors/P8 steps {F/p8_steps:.3f}')
