from collections import defaultdict
from csv import DictReader
rows=defaultdict(list)
for row in DictReader(open('actual.csv')):
    r={k:int(v) for k,v in row.items()}
    rows[r['B'],r['policy']].append(r)
print('B/policy',*rows.keys())
for k in list(r)[3:]:
    print(k,*[sum(u[k] for u in g) for g in rows.values()])
for g in rows.values():
    assert len(g)==431
