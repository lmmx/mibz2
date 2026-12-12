import csv
from collections import Counter
from fractions import Fraction
def read(p):
    with open(p+'.tsv') as f:
        return [Counter({k:int(v) for k,v in a.items()}) for a in csv.DictReader(f,delimiter='\t')]
blocks=read('interval_blocks')
trace=read('trace')
assert len(blocks)==len(trace)==431*3
sumq=[Counter() for _ in range(3)]
for a,b in zip(blocks,trace):
    assert a['i']==b['block'] and all(a[k]==b[k] for k in ('kind','lines','demand','free'))
    assert a['a']>=a['a2']>=a['b']>=a['b2']
    sumq[a['kind']].update(a)
r={}
for a in read('intervals'):
    j=a['kind'];m=a['mode'];k=a['k'];d=a['dram'];t=a['t']
    tag='2' if m&1 else ''
    assert a['n']==4*sumq[j]['demand']
    assert a['m1']==4*sumq[j]['a'+tag] and a['m2']==4*sumq[j]['b'+tag]
    assert a['extra']==4*sumq[j]['miss'+str(k)+('p' if m&1 else '')]
    base=a['n']*a['l1']+(a['l2']-a['l1'])*a['m1']+(a['l3']-a['l2'])*a['m2']
    assert a['base']==base
    h=d-a['l3'];z=a['cap']
    n,den=(base*t+h*(a['low']+a['rest']*t),k*t+h*z) if t else (base,k)
    assert n==a['num'] and den==a['den']
    v=Fraction(n,den);v0=Fraction(base,k);ve=Fraction(base+h*a['extra'],k)
    assert v0<=v<=ve
    assert (j,m,k,d) not in r
    r[j,m,k,d]=[v0,v,ve]
assert len(r)==432
for j,a in enumerate(sumq):
    print(['Page','Cached','Perfect'][j],'x1 serial events, optimistic private minimum misses at 512,4096 and 576,4672 lines')
    print(*(a[k] for k in ('demand','a','b','a2','b2')))
    for m in range(4):
        hz=[4905,4905,5300,5300][m]
        print('case',m,hz,'MHz. ms x4. k | unlimited | shared at 64,100,180,300,400 | fixed at 300 | necessary concurrent speedup at 83.88 for shared 300')
        for k in [5,7,9,10,18,20]:
            v,b,y=r[j,m,k,300]
            row=[v]+[r[j,m,k,d][1] for d in [64,100,180,300,400]]+[y]
            assert row[1:6]==sorted(row[1:6])
            print(k,*(round(float(w)/(1000*hz),3) for w in row),round(float(b)/(83880*hz),4))
