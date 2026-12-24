#!/usr/bin/env python3
"""s6: (a) i9 L2 residency of the K-T piece tables for W1 (one block per lane group) and W2 (two co-resident blocks,
R4 simd-realisation allowance S2), Mv32 (prb), the R4 forest-DP tables, the C-thin run table, V5-D group-order link
reads and per-run / per-row acquisition tables; (b) the P10 prefix-reuse SIMD form composed with R4's gather-free
K-T tiers.  Arithmetic only (block-costs.tsv + R2 all233 census).  Uniform-random L2 hit model for a contiguous
table of S bytes: hit = min(1, C_eff/S), C_eff = 224 KiB (256 KiB minus 32 KiB for streams, lane state, stack) or
256 KiB (optimistic).  A miss is charged as one L3-MLP hop instead of one L2-MLP hop:
rand_hop_mlp_open_l3 4.45 - rand_hop_mlp_open_l2 1.33 = 3.12 ns (i9p:4961-4968, 10T)."""
import csv, glob, json
ROOT = '/home/user/mibz2/research'
KB = 1024
costs = {int(r['block']): r for r in csv.DictReader(open(f'{ROOT}/cost-map/results/block-costs.tsv'), delimiter='\t')
         if r['is_open'] == '1'}
tow = {}
for f in sorted(glob.glob(f'{ROOT}/inversion-discovery/rounds/R2/cut-orbit-bands/all233.*.jsonl')):
    for l in open(f):
        d = json.loads(l); tow[d['id']] = d
ids = sorted(costs)
DL = 4.45 - 1.33
THIN = 3_534_847 / 15_141_602             # thin runs / maximal runs (R4 lyndon-thin-predictor x1 counts; BRIEF r)
blk = []
for b in ids:
    c = {k: int(float(v)) for k, v in costs[b].items()}; t = tow[b]
    pieces = t['n_strips'] + t['n_roots']
    blk.append(dict(id=b, m=c['m'], n=c['n'], r=t['r'], bands=c['bands'],
                    look=t['band_word_bytes'] + c['bands'],          # lookups = steps + bands (P10 table)
                    soa=16 * 1.065 * pieces, mv32=32 * 1.065 * pieces,
                    forest=4 * t['r'] + 8 * THIN * t['r'], runtab=8 * t['r'], links=4 * c['m'], rowtab=4 * c['n']))
LOOK = sum(x['look'] for x in blk)
print(f'blocks {len(blk)}  lookups {LOOK:,}  (P8 count 12,072,613)')

def miss(S, C): return max(0.0, 1.0 - C / S)

for C in (224 * KB, 256 * KB):
    print(f'\n## C_eff = {C // KB} KiB')
    # W1
    w1 = sum(x['look'] * miss(x['soa'], C) for x in blk) / LOOK
    mv = sum(x['look'] * miss(x['mv32'], C) for x in blk) / LOOK
    # W2: consecutive pairs in id order; worst: largest with largest
    pairs = [(blk[i], blk[i + 1]) for i in range(0, len(blk) - 1, 2)]
    w2 = sum((a['look'] + b['look']) * miss(a['soa'] + b['soa'], C) for a, b in pairs) / sum(a['look'] + b['look'] for a, b in pairs)
    big = sorted(blk, key=lambda x: -x['soa']); wp = [(big[i], big[i + 1]) for i in range(0, len(big) - 1, 2)]
    w2w = sum((a['look'] + b['look']) * miss(a['soa'] + b['soa'], C) for a, b in wp) / sum(a['look'] + b['look'] for a, b in wp)
    over = sum(1 for a, b in pairs if a['soa'] + b['soa'] > C)
    for name, f, steps in [('P8 K-T SoA W1', w1, 11_613_622), ('P8 K-T SoA W2 id-order pairs', w2, 11_613_622),
                           ('P8 K-T SoA W2 worst pairing', w2w, 11_613_622), ('P10 K-T SoA W2 id-order pairs', w2, 4_961_365),
                           ('prb Mv32 W1', mv, 4_961_365), ('P8 walk16 Mv32-like 32 B W1', mv, 11_613_622)]:
        print(f'{name:32s} L2-miss share {f:.4f}  surcharge {steps * f * DL / 1e6:6.2f} ms x1 ({steps:,} lane-steps)')
    print(f'  W2 id-order pairs over C_eff: {over} of {len(pairs)}')
    # other mechanisms, weights
    fr = sum(x['r'] * miss(x['forest'], C) for x in blk) / sum(x['r'] for x in blk)
    rt = sum(x['r'] * miss(x['runtab'], C) for x in blk) / sum(x['r'] for x in blk)
    lk = sum(x['m'] * miss(x['links'], C) for x in blk) / sum(x['m'] for x in blk)
    print(f'forest DP (run index 4r + DP 8 x thin): L2-miss share {fr:.3f} per access (weights r)')
    print(f'C-thin run table 8r:                    L2-miss share {rt:.3f}')
    print(f'V5-D group-order link reads 4m:         L2-miss share {lk:.3f} (weights m)')

def q(key, f=0.5):
    v = sorted(x[key] for x in blk); return v[min(len(v) - 1, int(f * len(v)))] / KB
print('\nsizes KiB med/p90/max: forest', round(q('forest'), 1), round(q('forest', .9), 1), round(max(x['forest'] for x in blk) / KB, 1),
      '| runtab', round(q('runtab'), 1), '| links', round(q('links'), 1), '| rowtab', round(q('rowtab'), 1), round(max(x['rowtab'] for x in blk) / KB, 1))
print('per-row table 4n > 2 MiB L3 share on', sum(1 for x in blk if x['rowtab'] > 2048 * KB), 'blocks')

# ---- (b) P10 prefix reuse, SIMD, gather-free K-T lane-steps (R4 tiers), x1 ms pf ----
OWN = 4_961_365; BANDS = 827_858; REUSED = 7_111_248
tiers = {  # lane-step ns (R4 F/M/R), per-band control ns, cache-write ns per own lookup, table+bal+comp-start, records/words/LONG, margins+bytelog
    'F': (1.33 * 1.016, 1.0 + 1.00 * 3.65 + 1.0, 0.10, 5.88 + 2.26 + 0.00, 1.45, 0.59),
    'M': (1.33 * 1.0 + 0.436, 1.5 + 1.25 * 3.65 + 2.0, 0.25, 6.82 + 3.50 + 0.84, 1.45, 0.59),
    'R': (1.99 * 1.177, 2.0 + 1.50 * 3.65 + 3.0, 0.50, 7.73 + 5.00 + 1.68, 4.90, 0.59),
}
print('\n## P10-SIMD (K-T lanes + per-lane path caches), ms x1 pf, budget 39.79, Open 47.84')
for t, (s, band, cache, table, rec, misc) in tiers.items():
    look = OWN * s / 1e6; bnd = BANDS * band / 1e6; cw = OWN * cache / 1e6
    tot = look + bnd + cw + table + rec + misc
    print(f'{t}: lookups {look:5.2f} + per-band control {bnd:5.2f} ({band:.2f} ns) + cache writes {cw:4.2f} + table/bal {table:5.2f}'
          f' + records {rec:4.2f} + misc {misc:4.2f} = {tot:5.2f}; margin {39.79 - tot:+6.2f}; saving {(47.84 - tot) / 8.05:+.2f} bars')
# P10.2 realised per-band control (scalar prb: 828K band starts at ~15-20 ns VM), at the container's Open ratio
for ratio, lab in [(0.734, 'i9 1T/VM Open 0.734'), (0.854, 'i9 pf/VM Open 0.854'), (1.0, 'unscaled')]:
    for vm in (15.0, 20.0):
        band = vm * ratio
        for t in ('M', 'R'):
            s, _, cache, table, rec, misc = tiers[t]
            tot = OWN * s / 1e6 + BANDS * band / 1e6 + OWN * cache / 1e6 + table + rec + misc
            print(f'  realised band control {vm:.0f} ns VM x {lab}: {band:5.2f} ns -> {t} total {tot:5.2f}, margin {39.79 - tot:+6.2f}')
