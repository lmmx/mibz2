"""Slot equivalence under both storage policies and VM paired totals."""
from collections import defaultdict,Counter
import csv,gzip
from statistics import median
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
for x in rows('yielding'):
    i,r,t,k,s,m=[x[q]for q in ('block','round','id','k','stride','mode')]
    assert sum(x[q]for q in cols[:-1])==x['total']
    assert i==sums[r,t]and 1<=r<=7
    sums[r,t]+=1
    assert not x['grown']
    if x['kind']==2:
        assert x['alloc']==k*1048576+16 and not x['cross']and not x['split']
    else:assert x['n']<=x['used']<=x['reserved']<=x['n']+4095*k
    if k>1 and not m:
        y=oracle[i,k,s]
        for a in 'n raw cuts wait rounds'.split():assert x[a]==y[a],(t,i,k,s,a,x[a],y[a])
    elif k==1 and x['kind']:
        y=oracle[i,8,256]
        assert x['rounds']==y['actions']-y['cuts']+x['cuts']and not x['wait']
    if x['kind']:
        q=(i,k,s,1 if m==2 else m);a=[x[j]for j in ('rounds','wait','cuts')]
        assert terms.setdefault(q,a)==a
    assert t not in jobs[i,r]
    jobs[i,r][t]=x
    group[t,r].update(x)
    peak[t]|=x
assert len(jobs)==431*7
for g in jobs.values():
    assert len(g)==15 and sorted(x['place']for x in g.values())==list(range(15))
names=['D']+[l+q for l in 'PF'for q in ('1','1s','2s','8s','8w','8p','8e')]
runs=range(1,8)
print('arm median round sum ms',*cols,'peakcore outside_and_loan loanalloc cuts rounds waits')
for t in range(15):
    g=[group[t,r]for r in runs];p=peak[t]
    for x in g:assert x['n']==209700196 and x['raw']==209706557
    print(names[t],*[round(median(x[k]for x in g)*1e-6,4)for k in cols],
          *[p[k]for k in 'core held alloc'.split()],
          *[g[0][k]for k in 'cuts rounds wait'.split()])
print('paired whole min median max wins, medians within large blocks, ratios by phase')
for a,c in ([(t,0)for t in range(1,15)]+[(t+7,t)for t in range(1,8)]+
            [(t+q,c+q)for q in (0,7)for t,c in ((2,1),(3,2),(4,2),(5,4),(6,5),(6,4),(7,4),(7,2))]):
    def ratios(k):
        return [group[a,r][k]/group[c,r][k]for r in runs]
    z=ratios('total')
    p=median(x[a]['total']/x[c]['total']for x in jobs.values()if x[a]['raw']>450000)
    print(names[a]+'/'+names[c],*[round(f(z),5) for f in (min,median,max)],sum(v<1 for v in z),
          round(p,5),*[round(median(ratios(k)),5)for k in cols[:-1]])
