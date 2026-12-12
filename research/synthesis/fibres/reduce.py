import csv,sys,collections
d={};u={};seen={}
for r in csv.DictReader(open(sys.argv[1])):
    k=int(r['width'])
    g=d.setdefault(k,collections.Counter())
    for j in r:
        if j=='max':g[j]=max(g[j],int(r[j]))
        elif j=='min':g[j]=min(g.get(j,99999999),int(r[j]))
        elif j not in ('block','width'):g[j]+=float(r[j]) if j in ('bits','held') else int(r[j])
    u[k]=u.get(k,0)+1
    seen.setdefault(k,set()).add(int(r['block']))
    n=int(r['bytes'])
    g['whole']+=n-64*max(0,n//64-1)
for k,g in sorted(d.items()):
    assert len(seen[k])==u[k]==431 and g['bytes']==209700196 and g['rows']==209706557
    print(k,' '.join(f'{a}={round(g[a],2)}' for a in 'flexible equal quartet bits held arcs asked unknown pieces table whole long32 long128 long512 min max groups nodes'.split()))
