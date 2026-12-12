import sys
import csv
from collections import Counter

groups = {}
for row in csv.DictReader(open(sys.argv[1])):
    r = {k:int(v) for k,v in row.items()}
    if r['n'] < 10000:
        continue
    r.pop('block')
    g = groups.setdefault(r.pop('h'),Counter())
    g['blocks'] += 1
    g['peak'] = max(g['peak'],r.pop('depth'))
    g.update(r)

out = csv.DictWriter(sys.stdout,fieldnames=['h',*next(iter(groups.values())).keys()],lineterminator='\n')
out.writeheader()
for p,v in groups.items():
    out.writerow({'h':p,**v})
