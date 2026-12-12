import csv,sys
d={}
for r in csv.DictReader(open(sys.argv[1])):
    g=d.setdefault((int(r['kind']),int(r['budget'])),{})
    for k,a in r.items():g[k]=g.get(k,0)+int(a)
for k,r in sorted(d.items()):
    print(k,' '.join(f'{j}={r[j]}' for j in 'events tail known absolute regions longest closed moves rows possible reverse forward'.split()))
