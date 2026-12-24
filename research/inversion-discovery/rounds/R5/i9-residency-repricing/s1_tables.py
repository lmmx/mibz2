#!/usr/bin/env python3
"""s1: per-block random-access table sizes for Open and for each live CONDITIONAL mechanism, all 233 Open blocks.
Arithmetic only (no captures): research/cost-map/results/block-costs.tsv (Open counts) and the R2 tower census
rounds/R2/cut-orbit-bands/all233.*.jsonl (n_strips, n_roots, r, band_word_bytes, distinct_long_bytes, n_comp, ...).
Residency thresholds (i9-10900K-like): L1d 32 KiB, L2 256 KiB per core, L3 20 MiB / 10 threads = 2 MiB share.
VM (this container): L1d 48 KiB, L2 2 MiB per core, L3 260 MiB.
Record sizes: Open arena node 16 B (NarrowArena, out_scratch_flat.rs:2187), links u32, queues/codes u16 (open-structure
1.2, 1.6, 1.7), band record 16 B (as ws233.py), inline16 slot 16 B; P8 SoA piece 16 B, prb Mv32 32 B (P10),
tower walk tables per ws233.py; balanced pieces = 1.065 x (strips + roots) (P9.3 global factor)."""
import csv, glob, json, statistics as st
ROOT = '/home/user/mibz2/research'
KB = 1024
L1, L2, L3S = 32 * KB, 256 * KB, 2048 * KB
costs = {int(r['block']): r for r in csv.DictReader(open(f'{ROOT}/cost-map/results/block-costs.tsv'), delimiter='\t')
         if r['is_open'] == '1'}
tow = {}
for f in sorted(glob.glob(f'{ROOT}/inversion-discovery/rounds/R2/cut-orbit-bands/all233.*.jsonl')):
    for l in open(f):
        d = json.loads(l); tow[d['id']] = d
assert set(costs) == set(tow) and len(costs) == 233
rows = []
for b in sorted(costs):
    c = {k: int(float(v)) for k, v in costs[b].items()}; t = tow[b]
    m, n = c['m'], c['n']
    pieces = t['n_strips'] + t['n_roots']; pbal = 1.065 * pieces
    cut = t['strip_span_sum'] - t['strips_nested']; chain = t['chain_len_sum_nested'] + t['strips_nested']
    R = dict(
        id=b, n=n, m=m, r=t['r'], lookups=t['band_word_bytes'], bands=c['bands'],
        # Open (same work)
        o_records=2 * c['mtf_runs'], o_queue=2 * m, o_arena=16 * (c['init_nodes'] + 1), o_tape=c['put_bytes'] + 256,
        o_bands=16 * c['bands'], o_inline=16 * (256 + c['bands_short']), o_long=t['distinct_long_bytes'],
        o_links=4 * m, o_codes=2 * m, o_out=c['out_bytes'],
        # mechanisms
        p8_soa=16 * pbal, p8_mv32=32 * pbal, p8_words=t['band_word_bytes'],
        tow_tab=16 * t['n_comp'] + 4 * cut + chain + 8 * (t['max_depth'] + 1) + 8192,
        tow_stream=16 * c['bands'] + 16 * c['bands_short'] + t['band_word_bytes_long'],
        run_tab8=8 * t['r'],            # C-thin chain walk: run start u32 + LF base u32 per maximal run
        scratch=n,                      # orbit-ruling lazy claims: walk-order byte scratch
        bitmap=(m + 7) // 8,            # V5-D band-start bitmap
    )
    # phase live sets (random-access tables of the phase, plus write-once streams listed separately)
    R['o_elim_live'] = R['o_arena'] + R['o_tape']                       # Open elimination: arena + tape
    R['o_chase_live'] = R['o_links'] + R['o_codes']                     # Open chase: links (random) + code pages
    R['lazy_emit_live'] = R['scratch'] + R['o_out']                     # lazy claims emission: scratch read + output
    R['lazy_walk_live'] = R['o_links'] + R['scratch']                   # lazy claims walk: links + scratch writes
    rows.append(R)

def dist(key, w=None):
    v = sorted(r[key] for r in rows)
    q = lambda f: v[min(len(v) - 1, int(f * len(v)))]
    return f"{key:15s} min {v[0]/KB:8.1f}  med {q(0.5)/KB:8.1f}  p90 {q(0.9)/KB:8.1f}  max {v[-1]/KB:8.1f}  mean {st.mean(v)/KB:8.1f} KiB"

def frac(key, thr, wkey):
    tot = sum(r[wkey] for r in rows)
    sel = [r for r in rows if r[key] > thr]
    return len(sel), sum(r[wkey] for r in sel) / tot

print('# s1 per-block table sizes (233 Open blocks)')
for k in ['o_records', 'o_queue', 'o_arena', 'o_tape', 'o_elim_live', 'o_bands', 'o_inline', 'o_long', 'o_links', 'o_codes',
          'o_chase_live', 'o_out', 'p8_soa', 'p8_mv32', 'p8_words', 'tow_tab', 'tow_stream', 'run_tab8', 'scratch',
          'lazy_walk_live', 'lazy_emit_live', 'bitmap']:
    print(dist(k))
print()
print('# residency: blocks above a threshold and the share of the phase work (weight) they carry')
for key, wkey in [('o_arena', 'bands'), ('o_tape', 'bands'), ('o_elim_live', 'bands'), ('o_links', 'm'), ('o_chase_live', 'm'),
                  ('p8_soa', 'lookups'), ('p8_mv32', 'lookups'), ('tow_tab', 'bands'), ('run_tab8', 'r'), ('scratch', 'n'),
                  ('lazy_walk_live', 'n'), ('lazy_emit_live', 'n')]:
    out = []
    for name, thr in [('>32K', L1), ('>192K', 192 * KB), ('>256K', L2), ('>2M', L3S)]:
        nb, fr = frac(key, thr, wkey); out.append(f'{name} {nb:3d} blk {fr:5.3f}')
    print(f'{key:15s} (weight {wkey:7s}): ' + ' | '.join(out))
# combined Strips->Bands live set with streams (tables + write streams), the case P10/ws233 discuss
for r in rows:
    r['p8_soa_plus'] = r['p8_soa'] + r['p8_words'] + 16 * r['bands']
    r['p8_mv32_plus'] = r['p8_mv32'] + r['p8_words'] + 16 * r['bands']
    r['tow_plus'] = r['tow_tab'] + r['tow_stream']
    r['o_elim_plus'] = r['o_elim_live'] + r['o_bands'] + r['o_inline'] + r['o_long']
print()
for key, wkey in [('p8_soa_plus', 'lookups'), ('p8_mv32_plus', 'lookups'), ('tow_plus', 'bands'), ('o_elim_plus', 'bands')]:
    print(dist(key), end='  ')
    nb, fr = frac(key, L2, wkey); print(f'| >256K: {nb} blk, {fr:.3f} of {wkey}')
tot = {k: sum(r[k] for r in rows) for k in ['m', 'n', 'r', 'lookups', 'bands']}
print()
print('# totals x1', tot, 'pieces_bal x1', round(sum(r['p8_soa'] for r in rows) / 16))
# per-block means used in the text
print('# means per block: m', round(tot['m'] / 233), 'n', round(tot['n'] / 233), 'r', round(tot['r'] / 233),
      'lookups', round(tot['lookups'] / 233), 'bands', round(tot['bands'] / 233))
