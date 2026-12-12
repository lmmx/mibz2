import csv
from collections import defaultdict


def data(path):
    with open(path+'.tsv') as f:
        yield from csv.DictReader(f,delimiter='\t')


r=defaultdict(list)
for v in data('twoslots'):
    m,l,d,t,h,k,n=map(int,v.values())
    r[m,l].append((n,k,t,d,h))
print('layout budget successes least_changed varying method reverse height')
for (m,l),a in sorted(r.items()):
    assert len(a)==14
    ok=[q for q in a if q[-1]]
    print(m,l,len(ok),*min(ok,default=(0,0,0,0,0)))
print('layout target landing_bits height slot_classes choice')
p=list(data('choicelevel'))
for m,h0 in enumerate([11,10,11,14]):
    for h in (16,h0):
        q=[a for a in p if int(a['mode'])==m and int(a['height'])<=h]
        b=min(int(a['slots']) for a in q if a['kind']=='land')
        s,j=min((int(a['slots']),int(a['choice'])) for a in q if a['kind']=='best')
        print(m,h,b,next(int(a['height']) for a in q if a['kind']=='land'),s,j)
