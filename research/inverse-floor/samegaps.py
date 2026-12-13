import gzip,csv
from collections import Counter,defaultdict
from statistics import median
def rows(f):
    for r in csv.DictReader(f,delimiter='\t'):yield {k:int(v)for k,v in r.items()}
names=['all','clean','neutral','congruent','identical','front','tail','lose','gain']
groups=defaultdict(list)
with open('samegaps.tsv')as f:
    for d in rows(f):groups[d['mode']].append(d)
print('class accepted code_disjoint with_gap_constraint partial groups min med max')
for j,name in enumerate(names):
    g=groups[j]
    assert len(g)==233
    v=[x['groups']for x in g]
    print(name,*[sum(x[k]for x in g)for k in ('accepted','independent','separate','partial')],
          sum(v),min(v),median(v),max(v))
assert sum(x['groups']for x in groups[0])==17842
with gzip.open('gapdebt.tsv.gz','rt')as f:
    g=list(rows(f))
print('witnesses',len(g))
for label,sel in [('all',g),('neutral',[x for x in g if not x['real']]),
                  ('loss',[x for x in g if x['real']<0]), ('gain',[x for x in g if x['real']>0])]:
    print(label,len(sel),'hits and eligibility')
    print(*[(key,sum(x[key]for x in sel),sum(x[key]==x['hits']for x in sel))
            for key in ('hits','clean','distinct','free','equal','tail','negative','positive','neutral')])
    clean=[x for x in sel if x['clean']==x['distinct']==x['free']==x['hits']]
    print('simple witnesses',len(clean),'all predicted',sum(x['real']==x['delta']for x in sel))
    assert all(x['real']==x['delta']for x in clean)
