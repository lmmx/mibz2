"""CK. Independent counters and instrumented paired checks, x1 VM."""
import csv
from statistics import median
from collections import Counter
def read(path):
    with open(path+'.tsv') as f:
        for row in csv.DictReader(f,delimiter='\t'):
            yield Counter({k:int(v) for k,v in row.items()})
prior={(a['mode'],a['block']):a for a in read('joined')}
rows=[[[] for _ in range(4)] for _ in range(3)]
for a in read('arising'):
    m,k,i=a['mode'],a['arm'],a['block']
    assert i==len(rows[m][k])
    b=prior[m,i]
    for key in ('raw','decoded','ports'):assert a[key]==b[key]
    assert a['refs']==b['issued'] and a['fresh']==b['seed']-8
    assert a['deferred']==[b['seed']+4*b['words'],32+a['fresh']+a['deposit']//8+28+8*b['issued'],28+8*b['issued'],0][k]
    assert a['total']==sum(a[q] for q in ('init','build','bind','emit'))
    a['held']=a['reserved']+a['capacity']
    a['before_check']=a['early']+(0 if k<2 else a['resize'])
    # Logical decision payload. Side distinct only for the two-order case.
    a['late']=a['deferred']+(4 if k!=3 else 0)+(12*a['ports']+12 if a['ports']>1 else 0)
    a['active']=a['held']+a['strips']
    rows[m][k].append(a)
for m,arms in enumerate(rows):
    print('mode',m)
    x=arms[0]
    for k,r in enumerate(arms):
        assert len(r)==431
        s=Counter()
        for a in r:s.update(a)
        print('CSGW'[k], 'fresh refs stray grow early deposit deferred late resize before_check',
              *(s[z] for z in 'fresh refs stray grow early deposit deferred late resize before_check'.split()))
        if not m and k==1:assert s['late']==46264235
        print('   peaks reserved capacity held strips active',
              *(max(a[z] for a in r) for z in 'reserved capacity held strips active'.split()))
        print('   ms init build bind emit total',*(round(s[z]/1e6,3) for z in 'init build bind emit total'.split()))
        for z in ['build','total']:
            q=sorted(a[z]/b[z] for a,b in zip(r,x) if b['raw']>450000)
            assert len(q)==233
            print('  ',z,'paired q25 med q75 wins',*(round(v,5) for v in [q[58],median(q),q[174]]), sum(v<1 for v in q))
