"""Reconstruct the interleaved x1 trial. Round indices pair within a block."""
import csv
import gzip
from collections import Counter,defaultdict
from statistics import median

names=['Now','Group','One','Four','ClassOne','ClassFour','Queue']
keys='prep build bind write read total'.split()
g=defaultdict(Counter)
peak=defaultdict(Counter)
pairs=defaultdict(list)
ranks=Counter()
jobs=defaultdict(dict)
with gzip.open('own.tsv.gz','rt') as f:
    for d in csv.DictReader(f,delimiter='\t'):
        v=Counter({k:int(x) for k,x in d.items()})
        i,m,r,p,t=[v[k] for k in ('block','mode','round','place','arm')]
        assert i==ranks[m,r,t]
        ranks[m,r,t]+=1
        assert t not in jobs[i,m,r]
        jobs[i,m,r][t]=v
        assert v['total']==sum(v[k] for k in keys[:-1])
        g[m,r,t].update(v)
        peak[m,t]|=v
for (i,m,r),a in jobs.items():
    assert sorted(v['place']for v in a.values())==list(range(7))
    for t,v in a.items():
        for k in 'n parts short extra requests loan capacity zero'.split():assert a[0][k]==v[k]
        if t>=2:assert v['levels']==a[2]['levels']
for m in (0,1,2):
    runs=range(1,2 if m else 8)
    print('layout',m,'max outside loan, within loan, levels, median per-round sum in ms',*keys)
    for t in range(7):
        a=[g[m,r,t] for r in runs]
        p=peak[m,t]
        for r,x in zip(runs,a):
            assert ranks[m,r,t]==431 and x['zero']==0
            assert (x['n'],x['requests'])==(209700196,1962331)
        print(names[t],p['scratch'],p['capacity'],p['levels'],*[round(median(x[k] for x in a)*1e-6,4) for k in keys])
    print('ratio min median max wins ordered_by_round',len(runs))
    for x,y in [(t,0)for t in range(1,7)]+[(t,1)for t in range(2,7)]+[(3,2),(5,4),(5,3),(5,6),(4,6)]:
        def ratio(key):
            z=[g[m,r,x][key]/g[m,r,y][key] for r in runs]
            return [round(min(z),4),round(median(z),4),round(max(z),4),sum(q<1 for q in z)]
        eligible=[v for (i,j,r),v in jobs.items() if m==j and v[0]['n']>450000]
        share=round(median(v[x]['total']/v[y]['total'] for v in eligible),4)
        print(names[x]+'/'+names[y],*ratio('total'),'block',share,'build',ratio('build')[1],
              'write',ratio('write')[1] if y!=0 else '-')
    a=g[m,1,0]
    print('short overpaint',a['extra'],'short',a['short'],'commands',8*a['requests'])
