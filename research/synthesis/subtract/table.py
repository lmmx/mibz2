import sys,csv,collections
res={}
blocks=0
for r in csv.DictReader(open(sys.argv[1])):
    k=int(r['low']),int(r['high'])
    g=res.setdefault(k,collections.Counter())
    if k==(0,128):blocks+=1
    for s,v in r.items():
        if s in ('deep','base'):g[s]=max(g[s],int(v))
        else:g[s]+=int(v)
print('blocks',blocks)
for k,g in res.items():
    if k==(0,128):print(' '.join(f'{s}={g[s]}' for s in 'n m literals adjacent directed max_pairs dir short over16 full_lit triples deep base'.split()))
    print(*k,' '.join(f'{s}={g[s]}'for s in 'asked lines smaller equal skipped'.split()),'rate',round(g['skipped']/g['asked'],4))
