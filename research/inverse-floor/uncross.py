"""Bounds for adaptive rank partitions. Charge all n rows including the first."""
from collections import Counter
import csv
import probegrid

def rows(file):
    with open(file+'.tsv')as f:
        for r in csv.DictReader(f,delimiter='\t'):
            yield Counter({k:int(v)for k,v in r.items()})
t=sum(rows('uncrosstest'),Counter())
print('tiny totals',*[k+'='+str(t[k])for k in ('necklaces','partitions','closed','unique')])
q=list(rows('uncross'));assert len(q)==431
assert sum(x['n']for x in q)==209706557
for i,x in enumerate(q):
    assert i==x['block']
    for mode in ['mass','count']:
        x[mode]=min(x[mode+str(j)]for j in range(4))
    assert x['count']<=x['ends']and x['count']<=x['mass']<x['n']
    assert x['longest']<=x['mass']
    x['intervals']=x['n']-x['mass']
    x['run_locks']=x['ends']-x['count']
for name,s in [('all',q),('large',[x for x in q if x['n']>450000])]:
    t=sum(s,Counter())
    print(name,len(s))
    for k in ['n','ends','mass','count','intervals','run_locks']:
        print(k,t[k])
    for a,b in [('intervals','n'),('run_locks','ends')]:
        print('minimum fraction',a,round(t[a]/t[b],8))
        print('min p10 median p90 max',*[round(z,8)for z in probegrid.stats(x[a]/x[b]for x in s if x[b])[:-1]])
    print('free bound by rotation',*[t['mass'+str(j)]for j in range(4)])
