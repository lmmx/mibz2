import csv
from statistics import median
with open('twins.tsv')as f:
    rows=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(f,delimiter='\t')]
for j in range(5):
    g=[r for r in rows if r['order']==j]
    assert len(g)==233 and sum(r['n']for r in g)==209697662
    print('order',j,'min median max sum')
    for key in rows[0]:
        if key in ('order','block'):continue
        v=[r[key]for r in g]
        print(key,min(v),median(v),max(v),sum(v))
