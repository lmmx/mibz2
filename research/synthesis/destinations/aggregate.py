import csv
import sys
from collections import Counter

all_cases = {}
for word in csv.DictReader(open(sys.argv[1])):
    row = {k:int(v) for k,v in word.items()}
    if row['n'] < 10000:
        continue
    p = all_cases.setdefault(row['t'], Counter())
    p['blocks'] += 1
    p['peak'] = max(p['peak'],row['longest'])
    for k in ('block','t','longest'):
        row.pop(k)
    p.update(row)
output=csv.DictWriter(sys.stdout,fieldnames=['t',*next(iter(all_cases.values())).keys()],lineterminator='\n')
output.writeheader()
for t,z in all_cases.items():
    output.writerow({'t':t, **z})
