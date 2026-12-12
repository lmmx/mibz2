import csv,collections,sys
d={};u={}
for r in csv.DictReader(open(sys.argv[1])):
    k=(int(r['code']),int(r['width']))
    g=d.setdefault(k,collections.Counter())
    for j in r:
        if j=='largest':g[j]=max(g[j],int(r[j]))
        elif j!='width':g[j]+=float(r[j]) if j=='bits' else int(r[j])
    u[k]=u.get(k,0)+1
for k,g in sorted(d.items()):
    print(*k,u[k],' '.join(f'{a}={round(g[a],1)}' for a in 'tiles names single largest bits unresolved_rank unresolved_name unresolved_link unresolved_rows two_worlds swap several others nodes'.split()))
