#!/usr/bin/env python3
"""Aggregate sim_links.py outputs: law checks, m_b-interpolated x1 extrapolation, price ledger.
Inputs: sim.jsonl + sim_ext.jsonl (16 fresh blocks), calib9.jsonl (block 9, calibration only, excluded from
x1), cost-map block-costs.tsv (m_b of all 233 Open blocks), capture manifest (r_b).
Usage: python3 agg.py > agg.out
"""
import json, csv
import numpy as np

HERE = '/home/user/mibz2/research/inversion-discovery/rounds/R8/link-decoder-residency/'
D = [json.loads(l) for f in ('sim.jsonl', 'sim_ext.jsonl') for l in open(HERE + f)]
D.sort(key=lambda d: d['m'])
C9 = json.loads(open(HERE + 'calib9.jsonl').read())
bc = [r for r in csv.DictReader(open('/home/user/mibz2/research/cost-map/results/block-costs.tsv'), delimiter='\t') if r['is_open'] == '1']
man = {int(r['id']): r for r in csv.DictReader(open('/home/user/mibz2/research/inversion-discovery/data/wikidata/manifest.tsv'), delimiter='\t')}
M_all = np.array([int(r['m']) for r in bc]); R_all = np.array([int(man[int(r['block'])]['runs']) for r in bc])
LONG_X1 = sum(int(r['long_spells']) for r in bc)
MX1, RX1 = int(M_all.sum()), int(R_all.sum())
assert MX1 == 26567581 and RX1 == 15141602
ms = np.array([d['m'] for d in D], float)


def x1(key, per='row'):
    """m_b-interpolated x1 value of a per-probe fraction: sum f(m_b) m_b / sum m_b (or / r for per run)."""
    f = np.array([d[key] for d in D])
    fa = np.interp(M_all, ms, f)
    tot = (fa * M_all).sum()
    return tot / (MX1 if per == 'row' else RX1)


print('# A. Calibration')
print(f"block 9 lane1 D4 LRU 256K {C9['lane1_D4_lru256k']:.6f} (sim_b2.jsonl 0.200854); sample blocks (fit|held):",
      [d['block'] for d in D])
print()
print('# B. Per-block law checks (misses per retained-row probe; per maximal run = x m/r; per first visit of a thin run)')
print('| block | m | r | m/r | Open links KiB | D4 open12 LRU256 /row | /run | /first visit | D4 open12 OPT256 /run | D4 lane1 OPT256 /run | P(miss \\| first visit) D4 lane1 LRU | P(miss \\| other) | PK KiB | PK chain open12 LRU256 /row | /run | D2 open12 OPT256 /run |')
print('|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|')
for d in D:
    mr = d['m'] / d['r']; fv = d['first_visits']
    print(f"| {d['block']} | {d['m']} | {d['r']} | {mr:.3f} | {d['open4_kib']:.0f} | {d['open12_D4_lru256k']:.3f} | {d['open12_D4_lru256k']*mr:.3f} | "
          f"{d['open12_D4_lru256k']*d['m']/fv:.3f} | {d['open12_D4_opt256k']*mr:.3f} | {d['lane1_D4_opt256k']*mr:.3f} | {d['pw_first_miss']:.3f} | {d['pw_other_miss']:.3f} | "
          f"{d['open12_pk_kib']:.0f} | {d['open12_pk_chain_lru256k']:.3f} | {d['open12_pk_chain_lru256k']*mr:.3f} | {d['open12_D2_opt256k']*mr:.3f} |")
mx = max(d['open12_D4_lru256k'] * d['m'] / d['r'] for d in D)
print(f"max over blocks, Open D4 open12 LRU256 misses per maximal run: {mx:.3f}; max per first visit "
      f"{max(d['open12_D4_lru256k']*d['m']/d['first_visits'] for d in D):.3f}; max P(miss | first visit) {max(d['pw_first_miss'] for d in D):.3f}")
print()
print('# C. x1 per-probe miss fractions (m_b-interpolated over the 16 blocks; 233-block m_b from block-costs.tsv)')
rows = [('Open links D4, open12 (Open schedule)', 'open12_D4'), ('Open links D4, one lane', 'lane1_D4'),
        ('explicit 3.5 B (succ+code packed), one lane', 'lane1_D3.5'),
        ('packed successor 2.25 B (18 bit), open12', 'open12_D2.25'), ('u16 Q + fences 2 B, open12', 'open12_D2'),
        ('compressed 1 B, open12', 'open12_D1'), ('compressed 0.5 B, open12', 'open12_D0.5'),
        ('compressed 0.5 B, one lane', 'lane1_D0.5')]
X = {}
print('| layout, schedule | LRU 32K | LRU 256K | OPT 32K | OPT 256K | LRU256 per run | OPT256 per run |')
print('|---|---:|---:|---:|---:|---:|---:|')
for name, p in rows:
    v = {}
    for pol in ('lru32k', 'lru256k', 'opt32k', 'opt256k'):
        k = f'{p}_{pol}'
        v[pol] = x1(k) if k in D[0] else float('nan')
    X[p] = v
    pr = lambda pol: x1(f'{p}_{pol}', 'run') if f'{p}_{pol}' in D[0] else float('nan')
    print(f"| {name} | {v['lru32k']:.4f} | {v['lru256k']:.4f} | {v['opt32k']:.4f} | {v['opt256k']:.4f} | {pr('lru256k'):.4f} | {pr('opt256k'):.4f} |")
pk = {pol: x1(f'open12_pk_chain_{pol}') for pol in ('lru32k', 'lru256k')}
pka = {pol: x1(f'open12_pk_all_{pol}') for pol in ('lru32k', 'lru256k')}
print(f"| PK (2.25 B chain + code-run rank + pages), open12, chain loads | {pk['lru32k']:.4f} | {pk['lru256k']:.4f} | | | {x1('open12_pk_chain_lru256k','run'):.4f} | |")
print(f"| PK all 5 accesses per step (sum per step) | {pka['lru32k']:.4f} | {pka['lru256k']:.4f} | | | | |")
a1, a2 = X['open12_D4']['lru32k'] / 2.316, X['open12_D4']['lru256k'] / 2.316
print(f"calibration: Open D4 open12 per-probe x1 f1/f2 = {X['open12_D4']['lru32k']:.4f}/{X['open12_D4']['lru256k']:.4f}; "
      f"per line access (2.316 accesses/row, R2 C2 footprint-233) = {a1:.3f}/{a2:.3f} vs i9f projector 0.376/0.150 "
      f"(R2 C2 fully-assoc 0.380/0.142)")
print()

# ---------------- price ledger ----------------
P = dict(l1=0.67, l2=1.33, l3=4.45, k4=0.450, stage10=1.390, le16=0.52, byte=0.017, pdep=0.443, sel64=0.745, rank512=5.07, radix=2.9,
         bmiss=3.65, seq=0.006, wire_row=0.214, hop_l1_dep=1.024, hop_l2_dep=3.91)
UOP = (0.0391, 0.0513)
cap, crc, stores, d1 = 28.92, 10.09, 3.56, 13.85
room = cap - crc - stores
lit = sum(d['lit_rows'] for d in D) / sum(d['m'] for d in D)
sh = sum(d['short_rows'] for d in D) / sum(d['m'] for d in D)
lo = sum(d['long_rows'] for d in D) / sum(d['m'] for d in D)
short_x1 = sh * MX1
ms_ = lambda ns, cnt=MX1: ns * cnt / 1e6


def chase_ns(f1, f2, p1, scale=1.0):
    f1, f2 = f1 / scale, f2 / scale
    return (1 - f1) * p1 + (f1 - f2) * P['l2'] + f2 * P['l3']

print('# D. Links->Output at 10 GB/s (cap 28.92, prices.md s2; floors CRC 10.09 + stores 3.56, holes-output part2)')
print(f"room for chase + spelling = {room:.2f} ms x1 ({room*1e6/MX1:.3f} ns per retained row); R6 frame with D1 13.85: {cap-d1:.2f}")
print(f"word classes (16 blocks): literal {lit:.4f}, short {sh:.4f}, long {lo:.4f} of m; x1 long visits (block-costs) {LONG_X1:,}; short x1 ~ {short_x1:,.0f}")
print(f"D0 probe count: every exact link decoder reading all links makes m = {MX1:,} dependent probes (single cycle).")
print(f"  zero misses at L1 MLP 0.67 (10T, i9p:4954): {ms_(P['l1']):.2f} ms  -> {'CLOSED' if ms_(P['l1'])>room else 'open'} vs {room:.2f}")
print(f"  zero misses at chase_k4 0.450 (1T catalogue, L1-hot; CA-k4): {ms_(P['k4']):.2f} ms; residual for misses+spelling {room-ms_(P['k4']):.2f} ms = {(room-ms_(P['k4']))*1e6/MX1:.3f} ns/row")
print(f"  required L1 miss share at CA-k4, f2 = 0, L1 misses served at L2 MLP 1.33, spelling free: f1 <= {(room-ms_(P['k4']))*1e6/MX1/(P['l2']-P['k4']):.4f} per probe")
print()
print('| layout (x1 interpolated), fractions used | p1 | frame | f1 / f2 per probe | chase ms | + decode | body (spelling free) | vs room |')
print('|---|---:|---|---|---:|---:|---:|---:|')
cases = [('Open D4 open12 LRU', X['open12_D4']['lru32k'], X['open12_D4']['lru256k'], 0, 'explicit'),
         ('2 B explicit (u16 Q + fences) open12 OPT (min over policies)', X['open12_D2']['opt32k'], X['open12_D2']['opt256k'], 0, 'explicit'),
         ('2.25 B packed open12 OPT', X['open12_D2.25']['opt32k'], X['open12_D2.25']['opt256k'], 0, 'explicit'),
         ('1 B = EF(Q) 7.78 bit/row, open12 OPT, decode pdep 0.443 (favourable)', X['open12_D1']['opt32k'], X['open12_D1']['opt256k'], P['pdep'], 'compressed'),
         ('1 B = EF(Q), open12 OPT, decode sel64_ref 0.745', X['open12_D1']['opt32k'], X['open12_D1']['opt256k'], P['sel64'], 'compressed'),
         ('0.5 B ~ H1(L_R) 3.32 bit/row, open12 OPT, decode pdep 0.443 (understates: byte-alphabet select)', X['open12_D0.5']['opt32k'], X['open12_D0.5']['opt256k'], P['pdep'], 'compressed'),
         ('0.5 B ~ H1(L_R), open12 OPT, decode rank512 5.07', X['open12_D0.5']['opt32k'], X['open12_D0.5']['opt256k'], P['rank512'], 'compressed'),
         ('0.5 B one lane OPT (inconsistent with MLP prices), decode pdep 0.443', X['lane1_D0.5']['opt32k'], X['lane1_D0.5']['opt256k'], P['pdep'], 'compressed')]
for name, f1, f2, dec, kind in cases:
    for p1, fr in ((P['l1'], 'cited 10T'), (P['k4'], 'CA-k4')):
        for scale, sc in ((1.0, 'per probe'), (2.316, 'per access (calibrated, favourable)')):
            ns = chase_ns(f1, f2, p1, scale)
            body = ms_(ns) + ms_(dec)
            print(f"| {name} | {p1} | {fr}, {sc} | {f1:.3f} / {f2:.3f} | {ms_(ns):.2f} | {ms_(dec):.2f} | {body:.2f} | {room-body:+.2f} |")
print()
print(f"Non-chase readers of all links (distribution / sort-based list ranking): >= one realised pass radix_pass_4b 2.9 ns/item (i9p:5111, 10T) = {ms_(P['radix']):.2f} ms > {room:.2f} (R6 B2: one pass already costs more than a probe).")
E = [json.loads(l) for l in open(HERE + 'entropy.jsonl')]
Me = sum(e['m'] for e in E)
print(f"Compressed successor forms (entropy.jsonl, 16 blocks, m-weighted): EF(Q) {sum(e['ef_bits']*e['m'] for e in E)/Me:.3f} bit/row "
      f"(max block {max(e['ef_kib'] for e in E):.1f} KiB < 256 KiB on 16/16); H0(L_R) {sum(e['h0_bits']*e['m'] for e in E)/Me:.3f}; H1(L_R) {sum(e['h1_bits']*e['m'] for e in E)/Me:.3f}; "
      f"explicit field ceil(log2 m_b) = {min(e['explicit_bits'] for e in E)}-{max(e['explicit_bits'] for e in E)} bits (>= 16 on all 233: min m_b 65,112 > 2^15)")
print()
print('Spelling lower bounds not needed for the closure (body above is spelling-free). For reference: short visits x word_copy_le16 0.52'
      f' less their bytes (~0.017 x 8 B) = {short_x1*(0.52-0.017*8)/1e6:.2f} ms; long visits at 0 beyond bytes (favourable) or at the'
      f' measured long visit 9.43 ns: {LONG_X1*9.43/1e6:.2f} ms.')
print()
print('# E. PK lever (Open-internal constant factor; Runs->Output, not 10 GB/s): packed successor + code-run rank')
f1o, f2o = X['open12_D4']['lru32k'], X['open12_D4']['lru256k']
f1p, f2p = pk['lru32k'], pk['lru256k']
for scale, sc in ((2.316, 'calibrated per access (consistent with chase stage 1.390)'), (1.0, 'per probe at sheet MLP premia (upper)')):
    d_ns = ((f1p - f1o) * (P['l2'] - P['l1']) + (f2p - f2o) * (P['l3'] - P['l2'])) / scale
    print(f"  {sc}: delta chase {d_ns:+.3f} ns/row = {ms_(d_ns):+.2f} ms x1 (f1 {f1o:.3f}->{f1p:.3f}, f2 {f2o:.3f}->{f2p:.3f})")
for u in UOP:
    print(f"  extra uops: chain unpack +3, code-run rank +6 = 9/row x {u} = {ms_(9*u):.2f} ms; packed wiring +3/row = {ms_(3*u):.2f} ms")
print(f"  note: the Open baseline stream carries no page/aux accesses while PK's does (PK chain misses include that pollution): the delta favours Open")
print()
print('# F. Tiled chase TC(K, W): exact schedule; chain misses of the tiled order vs natural order (4-way LRU 256K)')
print('| block | m | natural open12 D4 | TC K2 W1024 | TC K2 W8192 | TC K4 W8192 | switches/step K2 W8192 | sweeps | reload B/step | touched lines/step |')
print('|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|')
for d in D:
    t = {(x['K'], x['W']): x for x in d['tiled']}
    k = t[(2, 8192)]
    print(f"| {d['block']} | {d['m']} | {d['open12_D4_lru256k']:.3f} | {d['tiledLRU_K2_W1024_D4_256k']:.3f} | {d['tiledLRU_K2_W8192_D4_256k']:.3f} | "
          f"{d['tiledLRU_K4_W8192_D4_256k']:.3f} | {k['switches']/d['m']:.3f} | {k['sweeps']} | {k['reload_B_per_step']:.0f} | {k['touched_lines_per_step']:.3f} |")
worse = sum(d['tiledLRU_K2_W8192_D4_256k'] > d['lane1_D4_lru256k'] for d in D)
print(f"TC K2 W8192 tiled order misses more than the natural one-lane order on {worse}/16 blocks; x1: natural lane1 {x1('lane1_D4_lru256k'):.4f}, "
      f"open12 {x1('open12_D4_lru256k'):.4f}, TC K2 W8192 {x1('tiledLRU_K2_W8192_D4_256k'):.4f}, TC K2 W1024 {x1('tiledLRU_K2_W1024_D4_256k'):.4f}")
sw = np.mean([[x['switches'] / d['m'] for x in d['tiled']] for d in D], 0)
print('mean switches/step over (K,W) in (2,4,8)x(96,1024,8192):', np.round(sw, 3).tolist())
print(f"lane state footprint W=8192: page tails 8192 x 64 B = 512 KiB > L2 (cannot be resident); W=1024: 64 KiB")
