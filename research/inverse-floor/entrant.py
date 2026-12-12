"""Recompute slot accounts from individual-block trial rows."""
import csv
import gzip
from collections import Counter,defaultdict
from statistics import median

groups=defaultdict(Counter)
maximum=defaultdict(Counter)
jobs=defaultdict(list)
known={}
with gzip.open('entrant.tsv.gz','rt')as f:
    for row in csv.DictReader(f,delimiter='\t'):
        p=Counter({k:int(v) for k,v in row.items()})
        s,k,i=[p[x] for x in ('stride','slots','block')]
        assert i==len(jobs[k,s])
        assert p['actions']+p['wait']+p['tail']==k*p['rounds']
        assert p['lost']==p['wait']+p['tail']
        assert p['actions']==p['first']+p['open']+p['copies']+p['cuts']
        facts=[p[z] for z in 'first open copies extra zero longcopy n raw single'.split()]
        assert known.setdefault(i,facts)==facts
        p['one']=p['actions']+1-p['cuts']
        groups[k,s].update(p)
        maximum[k,s]|=p
        jobs[k,s].append(p)
assert len(groups)==42 and len(known)==431
print('k stride cuts slots_eff wait% tail% extra% probes foreign% maxpaths maxlane maxstack maxlive maxW maxbody maxactions')
for (k,s),x in sorted(groups.items()):
    assert len(jobs[k,s])==431 and x['raw']==209706557 and x['n']==209700196
    assert x['first']==15148124 and x['copies']==5413897 and x['open']==1969838
    w=k*x['rounds'];y=maximum[k,s]
    print(k,s,x['cuts'],round(x['one']/w,6),
          *[round(100*z/w,3)for z in(x['wait'],x['tail'],x['cuts']-431)],
          x['probes'],round(100*x['elsewhere']/x['longcopy'],3),
          *[y[z]for z in 'peakpath peak scope live maxwait maxdef maxcalls'.split()])
print('fewest cuts among successes (otherwise best efficiency)')
print('k stride one rounds eff min_big med_big passed_big of_big equal_reservation_bytes crossbytes waits tails')
for k in sorted(set(q[0]for q in groups)):
    rates=[(x['one']/(k*x['rounds']),s)for(j,s),x in groups.items()if j==k]
    _,s=max((v for v in rates if v[0]>=.90),key=lambda v:v[1],default=max(rates))
    x=groups[k,s]
    rows=jobs[k,s]
    b=[u['one']/(k*u['rounds'])for u in rows if u['raw']>450000]
    print(k,s,x['one'],x['rounds'],round(x['one']/(k*x['rounds']),6),
          round(min(b),4),round(median(b),4),sum(z>=.9 for z in b),len(b),
          k*maximum[k,s]['peak'],x['across'],x['wait'],x['tail'])
