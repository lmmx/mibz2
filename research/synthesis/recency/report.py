import csv,collections
c=collections.defaultdict(collections.Counter)
for x in csv.DictReader(open('local.csv')):
    if not x.get('gt8') or int(x['n'])<500000: continue
    v=c[int(x['k'])]
    for w,s in x.items():
        if w.startswith('max') or w=='depth': v[w]=max(v[w],int(s))
        elif w not in ('block','n','sigma','k'):v[w]+=int(s)
for k,a in c.items():print(k,round(a['short']/a['events'],4),dict(a))
