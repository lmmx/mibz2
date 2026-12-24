"""Summarise E1/E3/E4 raw outputs into the tables of lyndon-cycle-splitting.md."""
import collections, re, glob
import numpy as np
rows = []
for f in ('e1_b001.txt', 'e1_fit3.txt', 'e1_held4.txt'):
    for line in open(f):
        if line.startswith('id') or not line.strip():
            continue
        c = line.rstrip('\n').split('\t')
        rows.append(dict(id=int(c[0]), fam=c[1], K=int(c[2]), cyc=int(c[3]), maxl=int(c[4]), le64=int(c[6]),
                         b64=int(c[7]), D=int(c[8]), dedup=int(c[9]), dup=int(c[11]), T1=c[13] == 'True'))
n = {1: 899931, 387: 899959}
by = collections.defaultdict(list)
for r in rows:
    by[r['fam']].append(r)
print("E1 (8 blocks: fit 1,47,120,41; held-out 218,305,387,399)")
print("| family | selection | K moved rows (min-max) | cycles (min-max) | largest cycle / n (min-max) | cycles <= 64 B (bytes) | dedup bytes | duplicate cycles | T1 law |")
print("|---|---|---:|---:|---:|---:|---:|---:|---|")
sel = dict(F1_all='blind', F1_thick='blind', F1_thin='blind', F1_lcp32='ORACLE', F1_per='ORACLE', N1_head='blind (non-standard)')
for fam, rs in by.items():
    ids = sorted(r['id'] for r in rs)
    assert len(ids) == 8, (fam, ids)
    K = [r['K'] for r in rs]; cy = [r['cyc'] for r in rs]
    fr = [r['maxl'] / n.get(r['id'], 900000) for r in rs]
    le = sum(r['le64'] for r in rs); bb = sum(r['b64'] for r in rs)
    print(f"| {fam} | {sel.get(fam, 'blind (random subset)')} | {min(K):,}-{max(K):,} | {min(cy)}-{max(cy)} | {min(fr):.3f}-{max(fr):.3f} | {le} ({bb} B) | {sum(r['dedup'] for r in rs)} | {sum(r['dup'] for r in rs)} | {'all hold' if all(r['T1'] for r in rs) else 'FAIL'} |")
print()
print("all-family totals: configurations", len(rows), "dedup bytes", sum(r['dedup'] for r in rows), "duplicate cycles", sum(r['dup'] for r in rows))
# Ewens(1) reference for a uniform random permutation of n = 900000
H = sum(1.0 / k for k in range(1, 900001))
print(f"uniform random permutation n=900000: E[cycles] = H_n = {H:.2f}; E[largest]/n = 0.6243 (Golomb-Dickman)")
allc = [r['cyc'] for r in by['F1_all']]
print("F1_all cycles mean", np.mean(allc), "largest/n mean", np.mean([r['maxl']/n.get(r['id'],900000) for r in by['F1_all']]))
# E3
print()
fb = []; ex = []
for line in open('e3_8blocks.txt'):
    if '\tFb\t' in line:
        d = dict(kv.split('=') for kv in line.split('\t')[2:-1])
        fb.append(d)
    if 'T5-excision' in line:
        d = dict(kv.split('=') for kv in line.split('\t')[2:-1])
        ex.append(d)
print("E3 Fb: transpositions", [int(d['transpositions']) for d in fb], "cycles", [int(d['cycles']) for d in fb],
      "max_frac", [float(d['max_frac']) for d in fb], "dedup", sum(int(d['dedup']) for d in fb))
tot = lambda k: sum(int(d[k]) for d in ex)
print("E3 T5: strips", tot('strips'), "cycles==pred", all(d['cycles'] == d['pred_cycles'] for d in ex),
      "dup", tot('dup'), ">= pred", tot('pred_dup'), "dedup", tot('dedup'), "excised rows", tot('excised'),
      "excised retained (Open visits)", tot('excised_retained'), "cuts", tot('cuts'),
      "all checks", all(d['res_rows_ok'] == 'True' and d['res_order_ok'] == 'True' and d['first_return_ok'] == 'True' for d in ex),
      "p_in_copy blocks", sum(d['p_in_copy'] == 'True' for d in ex))
print(f"   excised rows already unvisited by Open: {1 - tot('excised_retained')/tot('excised'):.4f}; cuts per removed visit {tot('cuts')/tot('excised_retained'):.2f}")
# E4
print()
e4 = collections.defaultdict(list)
for line in open('e4_8blocks.txt'):
    c = line.rstrip('\n').split('\t')
    if len(c) < 10 or c[0] == 'id':
        continue
    e4[c[1]].append(dict(id=int(c[0]), groups=int(c[2]), sumw=int(c[3]), steps=int(c[7]), cuts=int(c[8]), rem=int(c[9]), m=int(c[10]), tg=int(c[12]), trem=int(c[13])))
for cl, rs in e4.items():
    M = sum(r['m'] for r in rs)
    N = sum(n.get(r['id'], 900000) for r in rs)
    print(f"E4 {cl}: groups {sum(r['groups'] for r in rs)}, chain steps {sum(r['steps'] for r in rs)} = {sum(r['steps'] for r in rs)/N:.2f} n "
          f"(per block {min(r['steps']/n.get(r['id'],900000) for r in rs):.2f}-{max(r['steps']/n.get(r['id'],900000) for r in rs):.2f} n), cuts {sum(r['cuts'] for r in rs)}, "
          f"removable visits {sum(r['rem'] for r in rs)} = {sum(r['rem'] for r in rs)/M:.4f} m (per block {min(r['rem']/r['m'] for r in rs):.3f}-{max(r['rem']/r['m'] for r in rs):.3f}); "
          f"tunnels: groups {sum(r['tg'] for r in rs)}, removable {sum(r['trem'] for r in rs)} = {sum(r['trem'] for r in rs)/M:.4f} m")
