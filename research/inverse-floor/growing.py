import csv
import gzip
from statistics import median
from collections import Counter,defaultdict

def rows(name):
    with gzip.open(name+'.tsv.gz','rt')as f:
        for row in csv.DictReader(f,delimiter='\t'):
            yield Counter({k:int(v)for k,v in row.items()})

oracle={(r['block'],r['slots'],r['stride']):r for r in rows('entrant')}
group=defaultdict(Counter)
peak=defaultdict(Counter)
jobs=defaultdict(dict)
terms={}
cols='setup route verify read total'.split()
sums=Counter()
for x in rows('growing'):
    i,r,t,k,s=[x[q]for q in ('block','round','id','k','stride')]
    assert sum(x[q]for q in cols[:-1])==x['total']
    assert i==sums[r,t]and 1<=r<=7
    sums[r,t]+=1
    assert not x['grown']
    assert x['n']<=x['used']<=x['reserved']<=x['n']+4095*k
    if k>1:
        y=oracle[i,k,s]
        for a in 'n raw cuts wait rounds'.split():assert x[a]==y[a],(t,i,k,s,a,x[a],y[a])
    elif x['kind']:
        y=oracle[i,8,256]
        assert x['rounds']==y['actions']-y['cuts']+x['cuts']and not x['wait']
    else:assert not x['rounds']and not x['wait']
    if x['kind']:
        q=(i,k,s);a=[x[j]for j in ('rounds','wait','used','split','cuts')]
        assert terms.setdefault(q,a)==a
    assert t not in jobs[i,r]
    jobs[i,r][t]=x
    group[t,r].update(x)
    peak[t]|=x
assert len(jobs)==431*7
for g in jobs.values():
    assert len(g)==13 and sorted(x['place']for x in g.values())==list(range(13))
names='D P1 P1s P2s P4s P8s P16s P4d P8d P16d J1 J4s J8s'.split()
runs=range(1,8)
print('s=stride256 d=stride64 P=scan J=joint')
print('arm median round sum ms',*cols,'peakcore outside_and_loan loanalloc reserved_max used_max waste_sum cuts split cross')
for t in range(13):
    g=[group[t,r]for r in runs];p=peak[t]
    for x in g:assert x['n']==209700196 and x['raw']==209706557
    print(names[t],*[round(median(x[k]for x in g)*1e-6,4)for k in cols],
          *[p[k]for k in 'core held alloc reserved used'.split()],
          g[0]['used']-g[0]['n'],*[g[0][k]for k in 'cuts split cross'.split()])
print('paired whole min median max wins, medians within large blocks, ratios by phase')
for a,c in ([(t,0)for t in range(1,13)]+[(t,1)for t in range(2,10)]+[(t,2)for t in range(3,7)]
            +[(10,1),(11,4),(12,5),(11,10),(12,10),(7,4),(8,5),(9,6)]):
    def ratios(k):
        return [group[a,r][k]/group[c,r][k]for r in runs]
    z=ratios('total')
    p=median(x[a]['total']/x[c]['total']for x in jobs.values()if x[a]['raw']>450000)
    print(names[a]+'/'+names[c],*[round(f(z),5) for f in (min,median,max)],sum(v<1 for v in z),
          round(p,5),*[round(median(ratios(k)),5)for k in cols[:-1]])
