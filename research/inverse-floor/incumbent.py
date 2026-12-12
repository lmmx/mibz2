from tolls import read
from align import collect
from collections import Counter
import csv
ref=collect('align_full',True)[1]
right={}
with open('phase.tsv') as f:
    for a in csv.DictReader(f,delimiter='\t'):
        if a['name']=='fixed' and a['w']=='3':right[int(a['i'])]=int(a['work'])
data=read('incumbent')
assert len(data)==431*4*6
by={(a['i'],a['d'],a['r']):a for a in data}
assert len(by)==len(data)
for (i,d,r),a in by.items():
    assert a['k']>=a['n']//3 and a['m1']>=a['m2']
    assert a['work']==4*a['k']+8*a['m1']+24*a['m2']
    assert a['target']<=a['work']
    if r:assert a['work']<=by[i,d,r-1]['target']
    else:
        v=ref['low'+str(d)+('b' if d==16 else 'a')][i]['work'] if d else right[i]
        assert a['work']==v
print('d r k m1 m2 actual next_upper changes | ms x4 | fit | margin cycles')
for d in [40,64,16,0]:
    for r in range(6):
        s=Counter()
        for i in range(431):s.update(by[i,d,r])
        cycles=4*s['work']
        print(d,r,*(s[k] for k in ('k','m1','m2','work','target','changes')),round(cycles/49050000,6),cycles<=4114314000,4114314000-cycles)
mix=[min((by[i,d,5]['work'],d) for d in [40,64,16,0]) for i in range(431)]
print('granted best initial at each job',sum(a for a,d in mix)*4/49050000,Counter(d for a,d in mix))
