#!/usr/bin/env python3
"""s2: within-Open VM->i9 scaling per stage, as a residency calibration.
VM: research/cost-map/results/stage-times-vm.tsv (per-block median us, summed over the 233 Open blocks = x1 ms).
i9: map/prices.md s3 1T x1 ms (stage_table.out; 0.5.35 profile). If a stage whose random table is L3-class on the
i9 (links ~400 KiB) scaled much worse than an L2-class stage (arena), the VM would flatter L3-class bodies."""
import csv
ROOT = '/home/user/mibz2/research'
vm = {}
for r in csv.DictReader(open(f'{ROOT}/cost-map/results/stage-times-vm.tsv'), delimiter='\t'):
    if r['is_open'] != '1':
        continue
    for k, v in r.items():
        if k.endswith('_med_us'):
            vm[k[:-7]] = vm.get(k[:-7], 0.0) + float(v) / 1000.0
i9_1t = dict(huffman_scan=31.73, mtf_rle2=27.48, pass1=29.67, elim_construct=7.80, elimination=25.96, elim_seal=8.56,
             wiring=6.73, chase_or_walk=33.24, spelling=37.67, rle1=47.68, crc=10.09)
i9_pf = dict(huffman_scan=34.84, mtf_rle2=32.27, pass1=33.41, elim_construct=8.82, elimination=29.35, elim_seal=9.67,
             wiring=8.99, chase_or_walk=38.07)
table = dict(elim_construct='arena 121 KiB (L2)', elimination='arena+tape 272 KiB med (L2/L3 edge)',
             elim_seal='nodes+inline+long ~170 KiB (L2)', wiring='bands seq, Q seq, links writes/band (L3 stream)',
             chase_or_walk='links 398 KiB med (L3-class, 15% miss@256K)', pass1='records seq, 256 queue streams',
             spelling='codes seq + inline/long ~50 KiB (L1/L2)')
print(f"{'stage':16s} {'VM x1 ms':>9s} {'i9 1T':>7s} {'1T/VM':>6s} {'i9 pf':>7s} {'pf/VM':>6s}  i9 random table")
for k in ['huffman_scan', 'mtf_rle2', 'pass1', 'elim_construct', 'elimination', 'elim_seal', 'wiring', 'chase_or_walk', 'spelling', 'rle1', 'crc']:
    v = vm.get(k, float('nan'))
    pf = i9_pf.get(k)
    print(f"{k:16s} {v:9.2f} {i9_1t[k]:7.2f} {i9_1t[k]/v:6.3f} " + (f"{pf:7.2f} {pf/v:6.3f}" if pf else f"{'-':>7s} {'-':>6s}") + f"  {table.get(k, '')}")
rep = ['elim_construct', 'elimination', 'elim_seal']
print('replaced Strips->Bands (arena+elim+seal): VM', round(sum(vm[k] for k in rep), 2), 'i9 1T', round(sum(i9_1t[k] for k in rep), 2),
      'pf', round(sum(i9_pf[k] for k in rep), 2), 'ratio pf/VM', round(sum(i9_pf[k] for k in rep) / sum(vm[k] for k in rep), 3))
print('chase+spelling: VM', round(vm['chase_or_walk'] + vm['spelling'], 2), 'i9 1T', round(i9_1t['chase_or_walk'] + i9_1t['spelling'], 2))
