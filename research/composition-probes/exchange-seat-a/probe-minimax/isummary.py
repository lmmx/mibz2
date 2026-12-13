"""Summaries of intervals.py output: worst/mean total interval probes by (sigma, n, p, r),
and where reading other offsets (full) beats following the primary path (path)."""
import csv, sys
from collections import defaultdict
print('sigma,n,p,r,classes,worst_full,worst_path,mean_full,mean_path,classes_full_lt_path')
for f in sys.argv[1:]:
    agg = defaultdict(list)
    for x in csv.DictReader(open(f)):
        agg[(int(x['sigma']), int(x['n']), int(x['p']), int(x['r']))].append((int(x['full']), int(x['path'])))
    for k, v in sorted(agg.items()):
        fu = [a for a, _ in v]; pa = [b for _, b in v]
        print(*k, len(v), max(fu), max(pa), f'{sum(fu)/len(v):.3f}', f'{sum(pa)/len(v):.3f}',
              sum(a < b for a, b in v), sep=',')
