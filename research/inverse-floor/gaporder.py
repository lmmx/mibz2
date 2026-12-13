"""Cross-check the local and global uniqueness tests."""
import csv
from collections import Counter
import probegrid

def rows(file):
    with open(file+'.tsv')as f:
        for r in csv.DictReader(f,delimiter='\t'):
            yield {k:int(v)for k,v in r.items()if k not in ('word1','word2','L1','L2')}
def key(r):return r['alphabet'],r['n'],r['k']
tab={key(r):r for r in rows('adjacent')}
tot=Counter()
for x in rows('gaptest'):
    a=tab.pop(key(x),None)
    if a:
        assert not(a['fail']or a['extra']or a['isolated'])
        assert a['ambiguous']==x['near']+x['far']+x['both']and a['necklaces']==x['necklaces']
        assert a['overlap_only']==x['near']
        tot['classes']+=a['classes']
    else:assert x['unique']==x['necklaces']
    for k in ['near','far','both','unique']:tot[k]+=x[k]
assert not tab
print('tiny classes and member visits',dict(tot))
print('peak reductions',dict(sum((Counter(x)for x in rows('mountain')),Counter())))
old=list(rows('unamb'))
pin=list(rows('gaporder'))
assert len(pin)==len(old)==431
for i,(a,x) in enumerate(zip(old,pin)):
    assert a['block']==i==x['block']and a['n']==x['n']
    assert a['unique']==x['height']==max(x['near_height'],x['far_height'])
    if x['height']>1:
        assert (abs(x['i']-x['j'])==1)==(x['near_height']==x['height'])
        assert 2<=x['changed_L']<=4 and x['changed_text']
        assert x['same_widths']<=x['same_runs']
    else:assert not(x['changed_L']or x['changed_text'])
for big in [0,1]:
    q=[x for x in pin if (x['n']>450000)==big and x['height']>1]
    print('large',big,'count',len(q),'near only at best',sum(x['near_height']>x['far_height']for x in q),
          'tie',sum(x['near_height']==x['far_height']for x in q),'far only',sum(x['near_height']<x['far_height']for x in q))
    print('min p10 median p90 max sum')
    for k in ('height','near_height','far_height','chords','triples','changed_L','changed_text','changed_boundaries'):
        print(k,*probegrid.stats(x[k]for x in q))
    for k in ('changed_L','same_runs','same_widths','changed_symbols'):
        print(k,dict(Counter(x[k]for x in q)))
    print('width preserving blocks',[x['block']for x in q if x['same_widths']])
