"""Summarise ./cg.sh outputs: steady-state per-rep counts per mode and per stage, per cell, and the E1 conversion.
usage: python3 cgsum.py TAG NBLOCKS CELLS RUNS   (CELLS = forward events summed over the TAG's blocks, one rep)
Conversion (MODEL s2 prices, ten workers, 4.881 GHz -> 0.2049 ns/cycle):
  ns = Ir/4 * 0.2049 + D1miss * 1.33 (L2 hit, MLP-inclusive) + LLmiss(256K) * 4.45 (L3 hit, MLP-inclusive)
       + LLmiss(2M) * 46.55 (4-lane DRAM line) + Bcm * 3.65
  (the task's additive form: a D1 miss that also misses L2 is charged 1.33 + 4.45; conservative)
"""
import sys
tag, nb, cells, runs = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4])
EV = ['Ir', 'I1mr', 'ILmr', 'Dr', 'D1mr', 'DLmr', 'Dw', 'D1mw', 'DLmw', 'Bc', 'Bcm', 'Bi', 'Bim']
def rd(f):
    ev = None
    for l in open(f):
        if l.startswith('events:'):
            ev = l.split()[1:]
        if l.startswith('summary:'):
            v = list(map(int, l.split()[1:]))
            return dict(zip(ev, v))
def steady(m, ll):
    a = rd(f'cg/{tag}.{m}.{ll}.r1.out'); b = rd(f'cg/{tag}.{m}.{ll}.r3.out')
    return {k: (b[k] - a[k]) / 2 for k in EV}
res = {}
for ll in ('262144', '2097152'):
    for m in ('setup', 'pre', 'ii', 'iii'):
        res[(m, ll)] = steady(m, ll)
def stage(m, base, ll):
    return {k: res[(m, ll)][k] - res[(base, ll)][k] for k in EV}
def conv(s256, s2m):
    d1 = s256['D1mr'] + s256['D1mw']; l2 = s256['DLmr'] + s256['DLmw']; l3 = s2m['DLmr'] + s2m['DLmw']
    ir = s256['Ir']; bm = s256['Bcm'] + s256['Bim']
    parts = dict(issue=ir / 4 * 0.2049, d1=d1 * 1.33, l2=l2 * 4.45, l3=l3 * 46.55, br=bm * 3.65)
    return parts, sum(parts.values())
print(f'{tag}: blocks {nb}, cells {cells} ({cells/nb:.0f}/blk), runs {runs} ({runs/nb:.0f}/blk); per-rep steady state')
for name, m, base, unit, per in [('pre (P1+P3+P4)', 'pre', 'setup', 'run', runs), ('ii constructor', 'ii', 'pre', 'cell', cells), ('iii constructor', 'iii', 'pre', 'cell', cells)]:
    a = stage(m, base, '262144'); b = stage(m, base, '2097152')
    parts, tot = conv(a, b)
    print(f'  {name:16s} per {unit}: Ir {a["Ir"]/per:7.2f}  D1m {(a["D1mr"]+a["D1mw"])/per:6.3f} (rd {a["D1mr"]/per:.3f})  '
          f'L2m {(a["DLmr"]+a["DLmw"])/per:6.3f} (rd {a["DLmr"]/per:.3f})  L3m {(b["DLmr"]+b["DLmw"])/per:6.4f}  Bcm {a["Bcm"]/per:6.3f}  '
          f'=> {tot/per:6.2f} ns/{unit} [issue {parts["issue"]/per:.2f} d1 {parts["d1"]/per:.2f} l2 {parts["l2"]/per:.2f} l3 {parts["l3"]/per:.2f} br {parts["br"]/per:.2f}]  '
          f'block {tot/nb/1e3:7.1f} us')
