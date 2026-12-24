#!/usr/bin/env python3
"""Per-block link/table bytes vs the i9 L2 (256 KiB) and L1 (32 KiB), all 233 Open blocks.

Inputs (no captures): cost-map block-costs.tsv (m, bands, bands_short, bands_long) and the capture manifest
(runs = maximal L runs r_b, records). Representations (bytes per block):
  open4      Open's links: 4 B per retained row (code<<bits | succ), src/open.rs:1858-1932
  succbits   successor only, packed: ceil(log2 m_b) bits per row (codes elsewhere)
  minexpl    explicit (succ, code): ceil(log2 m_b) + ceil(log2(256 + short + long bands)) bits per row
  q16bands   u16 thin queue Q (2 B/row, fences ~0) + one 16 B record per band (Q o tau form)
  lr_bands   retained subcolumn L_R (1 B/row) + 16 B per band (Q by select on L_R; select samples extra)
  runs2      the run records themselves, 2 B per record (input of Runs->Output)
  mv8        an 8 B/run move/select table over maximal runs (R5 N1 table)
  pk_aux     PK: ceil(log2 m_b)-bit successor + code-run bitmap (1 bit/row) + u16 prefix per 64 rows + 2 B per band
  ef_aux     EF(Q) at 7.86 bit/row (max of 16 sampled blocks, entropy.jsonl) + band-rank aux (1 bit + u16/64 rows) + 8 B per band
Usage: python3 census.py > census.out
"""
import csv, math
import numpy as np

BC = '/home/user/mibz2/research/cost-map/results/block-costs.tsv'
MF = '/home/user/mibz2/research/inversion-discovery/data/wikidata/manifest.tsv'

rows = [r for r in csv.DictReader(open(BC), delimiter='\t') if r['is_open'] == '1']
man = {int(r['id']): r for r in csv.DictReader(open(MF), delimiter='\t')}
assert len(rows) == 233
KiB = 1024
L2, L1 = 256 * KiB, 32 * KiB
rep = {k: [] for k in ('open4', 'succbits', 'minexpl', 'q16bands', 'lr_bands', 'runs2', 'mv8', 'pk_aux', 'ef_aux')}
mb, rb = [], []
for r in rows:
    b = int(r['block']); m = int(r['m']); bands = int(r['bands'])
    sh, lo = int(r['bands_short']), int(r['bands_long'])
    rr = int(man[b]['runs']); rec = int(man[b]['records'])
    mb.append(m); rb.append(rr)
    sb = math.ceil(math.log2(m))
    cb = math.ceil(math.log2(256 + sh + lo))
    rep['open4'].append(4 * m)
    rep['succbits'].append(m * sb / 8)
    rep['minexpl'].append(m * (sb + cb) / 8)
    rep['q16bands'].append(2 * m + 16 * bands)
    rep['lr_bands'].append(m + 16 * bands)
    rep['runs2'].append(2 * rec)
    rep['mv8'].append(8 * rr)
    rep['pk_aux'].append(m * (sb / 8 + 0.15625) + 2 * bands)
    rep['ef_aux'].append(m * (7.86 / 8 + 0.15625) + 8 * bands)
mb = np.array(mb); rb = np.array(rb)
print(f'blocks 233; m_b median {int(np.median(mb))} p90 {int(np.percentile(mb,90))} max {mb.max()} min {mb.min()} sum {mb.sum()}')
print(f'r_b median {int(np.median(rb))} p90 {int(np.percentile(rb,90))} max {rb.max()} sum {rb.sum()}; m/r x1 {mb.sum()/rb.sum():.4f}')
print(f'bytes/row that fit L2 at median m_b: {L2/np.median(mb):.3f}; p90 {L2/np.percentile(mb,90):.3f}; max-block {L2/mb.max():.3f}')
print(f'bytes/row that fit L1 at median m_b: {L1/np.median(mb):.3f}; min block {L1/mb.min():.3f}')
print()
print('| representation | median KiB | p90 KiB | max KiB | blocks > 256 KiB | blocks > 32 KiB |')
print('|---|---:|---:|---:|---:|---:|')
for k, v in rep.items():
    v = np.array(v, float)
    print(f'| {k} | {np.median(v)/KiB:.1f} | {np.percentile(v,90)/KiB:.1f} | {v.max()/KiB:.1f} | {(v > L2).sum()} | {(v > L1).sum()} |')
