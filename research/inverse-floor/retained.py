import sys,csv,math
from statistics import median
names=['D','Dkeep','L','Lkeep','A','Akeep','Dsolo','DsoloKeep']
c={}
for x in csv.DictReader(open(sys.argv[1]),delimiter='\t'):
    w,m,r=[int(x[k]) for k in ('workers','mode','round')]
    assert int(x['groups'])==(933 if m<6 else 1724)
    assert (int(x['bytes']),int(x['fold']))==(838800784,2207528678264994632)
    assert (w,m,r) not in c
    c[w,m,r]=tuple(float(x[k]) for k in ('ms','wait_ms','cpu_ticks','steal_ticks'))
usage={}
for q in open(sys.argv[2]):
    if q.startswith("usage "):
        m,w,g,init,trunc,cap,peak=map(int,q.split()[1:])
        assert g==(933 if m<6 else 1724)
        usage[w,m]=init,trunc,cap,peak
rounds=range(1,16)
assert set(c)=={(w,m,r) for w in [0,3] for m in range(8) for r in rounds}
print('w arm wall min max wait cpu steal5 init truncate cap peak')
for w in (0,3):
    for i,n in enumerate(names):
        t,q,p,s=zip(*(c[w,i,r] for r in rounds))
        print(w,n,*[round(j,2) for j in (median(t),min(t),max(t),median(q),10*median(p),10*median(s))],*usage[w,i])
print('band nominal',1-2*sum(math.comb(15,k) for k in range(4))/2**15)
print('test w wall 4th 12th min max wins CPU')
for a,b in [(1,0),(3,2),(5,4),(7,6),(3,1),(5,1),(5,3),(4,2),(3,0),(5,0),(0,6),(1,7),((1,6),(0,7)),((5,2),(3,4))]:
    if type(a)==int:a=(a,);b=(b,)
    label='*'.join(names[i] for i in a)+'/'+'*'.join(names[i] for i in b)
    for w in (0,3):
        def ratios(k):
            return sorted(math.prod(c[w,i,r][k] for i in a)/math.prod(c[w,i,r][k] for i in b) for r in rounds)
        x=ratios(0)
        print(label,w,*(round(i,5) for i in (median(x),x[3],x[-4],min(x),max(x),sum(i<1 for i in x),median(ratios(2)))))
