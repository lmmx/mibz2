import sys,csv,math
from statistics import median
names=['Dkeep','weighted','phase','raw_dense','w32','w64','w128','raw64']
c={}
for q in csv.DictReader(open(sys.argv[1] if len(sys.argv)>1 else 'placements.tsv'),delimiter='\t'):
    w,i,r=(int(q[k]) for k in ('workers','mode','round'))
    assert (int(q['bytes']),int(q['fold']),int(q['groups']))==(838800784,2207528678264994632,933)
    assert (w,i,r) not in c
    c[w,i,r]=[float(q[k]) for k in ('ms','wait_ms','cpu_ticks','steal_ticks')]
rs=range(1,12)
assert len(c)==2*len(names)*len(rs)
print('w arm median min max wait CPU steal_5 ratio/D 3rd 9th wins')
for w in (0,3):
    for i,label in enumerate(names):
        values=[c[w,i,r] for r in rs]
        t,q,p,s=zip(*values)
        ratio=sorted(c[w,i,r][0]/c[w,0,r][0] for r in rs)
        print(w,label,*[round(n,2) for n in (median(t),min(t),max(t),median(q),10*median(p),10*median(s))],
            *[round(n,4) for n in (median(ratio),ratio[2],ratio[-3])],sum(n<1 for n in ratio))
print('w numerator denominator wall 3rd 9th CPU')
for a,b in [([2],[1]),([2],[3]),([5],[7]),([5],[1]),([6],[5]),([2,7],[3,5]),([1,7],[3,5])]:
    for w in (0,3):
        def ratio(k):
            return sorted(math.prod(c[w,i,r][k] for i in a)/math.prod(c[w,i,r][k] for i in b) for r in rs)
        x=ratio(0)
        print(w,'*'.join(names[i] for i in a),'*'.join(names[i] for i in b),*(round(q,4) for q in [median(x),x[2],x[-3],median(ratio(2))]))
