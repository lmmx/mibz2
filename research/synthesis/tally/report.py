from collections import defaultdict
import csv
rows=defaultdict(list)
for row in csv.DictReader(open('actual.csv')):
    t={k:int(v) for k,v in row.items()}
    rows[t['w'],t['lazy']].append(t)
print('runs,gate',*rows.keys())
for k in list(t)[3:]:
    print(k,*[sum(x[k] for x in a) for a in rows.values()])
for v in rows.values():assert len(v)==431
