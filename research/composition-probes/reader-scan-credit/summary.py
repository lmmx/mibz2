"""Adjacent order-balanced pair means on log time, t intervals across cycles."""
from collections import defaultdict, Counter
import gzip
import json
import math
from pathlib import Path
from statistics import mean, median, stdev
import sys


def interval(logs):
    v = [mean(logs[i:i+2]) for i in range(0,len(logs),2)]
    mid = mean(v)
    half = {2:12.706205,4:3.182446}[len(v)]*stdev(v)/math.sqrt(len(v))
    return '%.4f [%.4f,%.4f]' % tuple(math.exp(x) for x in (mid,mid-half,mid+half))


def ratios(v,k):
    return [math.log(b[k]/a[k]) for a,b in v]


here = Path(__file__).resolve().parent
scan = defaultdict(dict)
for line in (here/'scan.txt').read_text().splitlines():
    f,i,arm,blocks,hits,moved,total,sig,ns = line.split()
    scan[f][int(i),arm=='true'] = dict(ns=int(ns), hits=int(hits), blocks=int(blocks),
                                       moved=int(moved),total=int(total))
for f,d in scan.items():
    v = [(d[i,False],d[i,True]) for i in range(8)]
    b = v[0][1]
    print(f,b['hits'],b['blocks'],round(b['moved']/b['total'],5),
          *[round(median(p[j]['ns'] for p in v)/1e6,3) for j in (0,1)],interval(ratios(v,'ns')))
observations = defaultdict(list)
for line in (here/'observe.txt').read_text().splitlines()[1:]:
    f,i,tot,hint,recv,accepted,probe,find,copy = line.split()
    t,h,r,q = [int(x)/1e6 for x in (tot,hint,recv,find)]
    observations[f].append([t,t-h,q,r,h-q-r,int(probe),int(copy)])
for f,rows in observations.items():
    assert len(rows)==4
    print(f,'mean ms total outside find receive other, search and copy B',
          *[round(mean(v),3) for v in zip(*rows)])
if '--scan' in sys.argv:
    sys.exit()
grid = defaultdict(dict)
order = []
ticks = stolen = 0
with gzip.open(here/'samples.jsonl.gz','rt') as stream:
    for line in stream:
        r = json.loads(line)
        cell = grid[r['name'],r['t']]
        key = r['layout'],r['pair'],r['arm']
        assert key not in cell
        cell[key] = r
        order.append(r)
        ticks += r['ticks']
        stolen += r['stolen']
assert len(grid)==19 and len(order)==592
print('timing RSS unusable, most frequent peaks in KiB',Counter(r['rss_kb'] for r in order).most_common(2))
memory = '--timing' not in sys.argv
if memory:
    rows = (here/'rss.txt').read_text().splitlines()[1:]
    for line,r in zip(rows,order,strict=True):
        i,name,t,l,a,k,h,n = line.split()
        assert (int(i),name,int(t),l,int(a),h,int(n)) == tuple(
            r[j] for j in ('pair','name','t','layout','arm','hash','out'))
        r['measured_peak_kib'] = int(k)
    print('memory-only rows',len(rows),'minimum KiB',min(r['measured_peak_kib'] for r in order))
print('stolen tick fraction',stolen/ticks)
print('name T layout paired wall 95% | EOF 95% | CPU 95% | throughput 95% | stock,test medians ms wall EOF post CPU | separate peak MiB, ratio, delta MiB')
for (name,t),cell in grid.items():
    n = 4 if name=='wikidata-distinct' else 8
    assert len(cell)==4*n
    for layout in ['D','J','DJ']:
        pairs = [[(cell[l,i,0],cell[l,i,1]) for i in range(n)] for l in layout]
        results = []
        for k in ['wall','last_byte_s','cpu']:
            results.append(interval([mean(z) for z in zip(*(ratios(v,k) for v in pairs))]))
        results.append(interval([-mean(z) for z in zip(*(ratios(v,'wall') for v in pairs))]))
        allpairs = sum(pairs,[])
        for method in ['wall','last_byte_s','post','cpu']:
            for j in [0,1]:
                results.append(round(1000*median(r[method] if method!='post' else r['wall']-r['last_byte_s']
                                                 for r in (p[j] for p in allpairs)),3))
        if memory:
            peak = [max(p[j]['measured_peak_kib'] for p in allpairs)/1024 for j in [0,1]]
            results.extend([round(x,3) for x in (*peak,peak[1]/peak[0],peak[1]-peak[0])])
        print(name,t,layout,*results)
