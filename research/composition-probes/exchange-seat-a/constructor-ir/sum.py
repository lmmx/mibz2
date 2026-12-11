"""Sum Callgrind's per-boundary dumps from build.py. Usage: sum.py OUTDIR"""
import re, sys
from pathlib import Path
runs, edges = 15141602, 10152696
print('variant,phase,dumps,Ir,Ir_per_run')
for name in ('full', 'compact', 'compact-giveaway'):
    tot = {}
    cnt = {}
    for f in sorted(Path(sys.argv[1], name).glob('cg.out*')):
        t = f.read_text(errors='replace')
        m = re.search(r'^desc: Trigger: Client Request: (\w+)', t, re.M)
        if not m:
            continue
        ir = int(re.search(r'^totals: (\d+)', t, re.M).group(1))
        tot[m.group(1)] = tot.get(m.group(1), 0) + ir
        cnt[m.group(1)] = cnt.get(m.group(1), 0) + 1
    all_ = 0
    for k in ('build', 'forest', 'routing'):
        all_ += tot.get(k, 0)
        print(f'{name},{k},{cnt.get(k,0)},{tot.get(k,0)},{tot.get(k,0)/runs:.2f}')
    print(f'{name},all,,{all_},{all_/runs:.2f}')
