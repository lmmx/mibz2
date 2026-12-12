from collections import defaultdict
import csv
v=defaultdict(list)
for row in csv.DictReader(open('cert.csv')):
    r={k:int(w) for k,w in row.items()}
    v[r["same"],r["strict"],r["guard"]].append(r)
print(*v)
for h in list(r)[4:]:
    print(h,*[(max if h.endswith('degree') else sum)(a[h] for a in y) for y in v.values()])
