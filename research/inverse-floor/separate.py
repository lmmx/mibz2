import gzip, csv,math
from collections import Counter
from statistics import median
with gzip.open('separate.tsv.gz','rt')as f:
    rows=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(f,delimiter='\t')]
for m in (20,22,24):
    g=[r for r in rows if r['m']==m]
    counts=Counter()
    prev={}
    for x in g:
        i=x['block']
        assert x['n']==counts[i]
        if i in prev:assert x['first']>=prev[i]+32
        prev[i]=x['last']
        counts[i]+=1
        x['span']=x['last']-x['first']+1
        x['bits']=math.log2(x['left']*x['right'])
    assert len(counts)==233
    def stats(v):
        v=sorted(v)
        return [round(y,4)for y in(min(v),v[len(v)//10],median(v),v[9*len(v)//10],max(v),sum(v))]
    print('m',m,'min p10 median p90 max sum')
    print('groups',*stats(counts.values()))
    for key in ('span','candidates','left','right','bits'):
        print(key,*stats([x[key]for x in g]))
    print('reaching',*[(z,sum(x['bits']>=z for x in g))for z in (20,28,30,32,34,36)])
