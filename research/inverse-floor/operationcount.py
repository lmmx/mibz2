import gzip,csv
from collections import Counter
def rows(name):
    with gzip.open(name+'.tsv.gz','rt')as f:
        for row in csv.DictReader(f,delimiter='\t'):
            yield {k:int(v)for k,v in row.items()}
q={(r['block'],r['group']):r for r in rows('operationcount')}
v=Counter()
for x in rows('probeproof'):
    r=q.pop((x['block'],x['group']))
    assert x['ops']==4*r['ops']and x['otherops']==4*r['altops']
    v[r['altops']-r['ops']]+=1
assert not q
print('all',sum(v.values()),'equal',v[0],'lost',sum(n for x,n in v.items()if x<0),'gained',sum(n for x,n in v.items()if x>0))
for k in range(min(v),max(v)+1):print(k,v[k])
