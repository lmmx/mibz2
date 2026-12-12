import csv
from collections import Counter
rows=[{k:int(v) for k,v in u.items()} for u in csv.DictReader(open('states.csv'))]
def total(k):return sum(r[k] for r in rows)
print(len(rows),total('symbols'),total('bits'))
for k in ('raw','shape','end','digits','groups','small','ports','edges','twodeep'):
    dist=Counter()
    for r in rows:dist[r[k]]+=r['bits']
    print(k,min(dist),max(dist),'weighted median',next(i for i in sorted(dist) if sum(v for j,v in dist.items() if j<=i)*2>=total('bits')))
    print('at most',[round(sum(v for j,v in dist.items() if j<=i)/total('bits'),6) for i in (8,12,16,24,32,48,64)])
    if k=='shape':print(sorted(dist.items()))
for k in ['cover8','cover16']:print(k,total(k),total(k)/total('bits'))
