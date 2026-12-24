"""Aggregate p1count.py outputs: per-block table, pooled ratios, x1 projection (233 Open blocks).
Exact x1 anchors (no projection): records 16,320,934; maximal runs 15,141,602 (census-text A: width 1 10,851,740,
width 2-16 3,534,847, width > 16 755,015); strips 755,021, init_nodes 1,802,974, m 26,567,581, n 209,697,662
(research/cost-map/results/block-costs.tsv sums). Projected items use pooled per-strip (or per-n) ratios.
Usage: python3 agg.py FILE.jsonl [FILE2.jsonl ...]"""
import sys, json

X1 = dict(n=209_697_662, r=15_141_602, records=16_320_934, thin1=10_851_740, thin2_16=3_534_847,
          thick=755_015, cont=1_179_332, strips=755_021, init_nodes=1_802_974, m=26_567_581, steps_p8=14_700_000)

rows = [json.loads(l) for f in sys.argv[1:] for l in open(f)]
keys = ['records', 'thin1', 'thin2_16', 'thick', 'cont', 'strips', 'm', 'thick_ge127', 'thick_w17_126', 'transitions',
        'thick_after_thick', 'chunks', 'epoch_runs', 'fpieces', 'fpieces_gap', 'lpieces', 'domain_gaps', 'open_img_gaps',
        'init_nodes_model', 'zero_domain_gaps', 'zero_img_gaps_open', 'merge_steps', 'bands_sim', 'steps',
        'band_starts_first_in_component', 'n', 'r']
tot = {k: sum(r[k] for r in rows) for k in keys}
print('blocks', [r['block'] for r in rows])
print('all checks pass:', all(all(v for k, v in r.items() if k.startswith('check')) for r in rows))
print()
print('| block | records | thin w=1 | thin 2-16 | thick | cont | strips | thick>=127 | transitions | thick after thick | chunks | F-pieces (gap) | domain gaps | Open img gaps | zero dom/img gaps | merge steps | steps | scan frag mean | scan dir6 mean |')
print('|---|' + '---:|' * 18)
for r in rows:
    print(f"| {r['block']} | {r['records']:,} | {r['thin1']:,} | {r['thin2_16']:,} | {r['thick']:,} | {r['cont']:,} | {r['strips']:,} | "
          f"{r['thick_ge127']:,} | {r['transitions']:,} | {r['thick_after_thick']:,} | {r['chunks']:,} | {r['fpieces']:,} ({r['fpieces_gap']:,}) | "
          f"{r['domain_gaps']:,} | {r['open_img_gaps']:,} | {r['zero_domain_gaps']:,}/{r['zero_img_gaps_open']:,} | {r['merge_steps']:,} | {r['steps']:,} | "
          f"{r['scan_frag_mean']:.2f} | {r['scan_dir6_mean']:.2f} |")
print()
s = tot['strips']
print('pooled per strip:')
for k in ['thick_ge127', 'transitions', 'thick_after_thick', 'fpieces', 'fpieces_gap', 'lpieces', 'domain_gaps', 'open_img_gaps',
          'zero_domain_gaps', 'zero_img_gaps_open', 'merge_steps', 'chunks', 'band_starts_first_in_component']:
    print(f'  {k}/strip = {tot[k] / s:.4f}  -> x1 {tot[k] / s * X1["strips"]:,.0f}')
print(f"  trips (127-merge loop) 1/2/3/4+: {[sum(r['trip_1_2_3_4p'][j] for r in rows) for j in range(4)]}")
print(f"  thin1 share of thin runs {tot['thin1'] / (tot['thin1'] + tot['thin2_16']):.4f}; cont per thick {tot['cont'] / tot['thick']:.4f}; "
      f"thick share of iterations {tot['thick'] / tot['r']:.4f}")
print(f"  steps / m = {tot['steps'] / tot['m']:.4f}; steps per strip = {tot['steps'] / s:.2f}")
print(f"  init_nodes_model / strip = {tot['init_nodes_model'] / s:.4f} (x1 exact 1,802,974 / 755,021 = {1802974 / 755021:.4f})")
# exact x1 split of gaps: domain + Open image gaps = init_nodes - strips (exact); split by pooled share
g = X1['init_nodes'] - X1['strips']
sh = tot['domain_gaps'] / (tot['domain_gaps'] + tot['open_img_gaps'])
print(f"  x1 nonempty gaps (exact) {g:,}; domain share {sh:.4f} -> domain {g * sh:,.0f}, Open image {g * (1 - sh):,.0f}")
print(f"  P8 image gaps / Open image gaps = {tot['fpieces_gap'] / tot['open_img_gaps']:.4f} (bucket splits)")
for bits in (5, 6, 7, 8):
    c = sum(r[f'dir{bits}_cells'] for r in rows)
    ppc = sum(r[f'dir{bits}_pieces_per_cell_mean'] * r[f'dir{bits}_cells'] for r in rows) / c
    print(f"  dir{bits}: cells x1 {X1['n'] / (1 << bits):,.0f} ({(1 << bits)}-row cells), pieces per cell {ppc:.3f}, "
          f"bytes per block (u16) {2 * 900000 / (1 << bits) / 1024:.1f} KiB")
for nm in ['scan_frag'] + [f'scan_dir{b}' for b in (5, 6, 8)]:
    h = [sum(r[nm + '_hist'][j] for r in rows) for j in range(6)]
    st = sum(h)
    mean = sum(r[nm + '_mean'] * r['steps'] for r in rows) / tot['steps']
    print(f"  {nm}: 0/1/2/3/4-8/9+ = {[round(x / st, 4) for x in h]}  mean {mean:.3f}")
