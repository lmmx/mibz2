"""Exact cyclic thresholds, without requiring a legal payload."""
from collections import Counter
import csv
from itertools import product
import probegrid,probeproof

def example(s):
    for n in range(1,10):
        seen={}
        for x in product(range(s),repeat=n):
            t=sorted(x[i:]+x[:i] for i in range(n))
            if x!=t[0]:continue
            for k in range(2,n+1):
                f=tuple(v[:k]for v in t)
                if len(set(f))!=n:continue
                if f in seen:return n,k,seen[f],x
                seen[f]=x
    raise AssertionError
for s in (2,3):print('smallest distinct edges, k>=2, alphabet',s,*example(s))
tests=Counter()
for r in csv.DictReader(open('unambtest.txt'),delimiter=' '):tests.update({k:int(v)for k,v in r.items()})
print('exhaustive',dict(tests))
q=[]
for row in csv.DictReader(open('unamb.tsv'),delimiter='\t'):
    x={k:int(v)for k,v in row.items()};q.append(x)
    assert x['block']==len(q)-1 and 1<=x['anchor_width']<=x['unique']<=min(x['max_lcp']+2,x['n'])
    if x['unique']==1:assert x['type']==0 and x['n']<=2
    else:assert x['type'] and x['changed_text'] and x['changed_L']
assert len(q)==431
for large in (0,1):
    g=[x for x in q if (x['n']>450000)==large];w=[x for x in g if x['type']]
    print('large',large,'count',len(g),'types',dict(Counter(x['type']for x in g)))
    print('min p10 median p90 max sum')
    for k in ('anchor_width','max_lcp','unique','vertices','branch','sorts','changed_text','changed_L'):
        print(k,*probegrid.stats(x[k]for x in (w if k.startswith('changed')else g)))
    print('distinct edges insufficient',sum(x['unique']==x['max_lcp']+2 for x in g))
    print('at unique length, repeated vertices excess visits',
          *probegrid.stats(x['n']-x['vertices']for x in g))
    print('top five unique window lengths, block',sorted([(x['unique'],x['block'])for x in g],reverse=True)[:5])
rows=list(probeproof.each('viewproof'))
for k in (2,4,8,17,32,64,129,257,512,1024,2048,4096,8192,16384,32768,65536):
    weak={x['block']for x in q if x['n']>450000 and x['unique']>k}
    legal={x['block']for x in rows if x['k']+1>=k}
    assert legal<=weak
    print('k',k,'ambiguous raw',len(weak),'at least that many steps with legal alternatives',len(legal))
