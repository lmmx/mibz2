"""Adjacent order-balanced pair means on log time, t intervals across cycles."""
from collections import defaultdict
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
if '--scan' in sys.argv:
    sys.exit()
grid = defaultdict(dict)
ticks = stolen = 0
with gzip.open(here/'samples.jsonl.gz','rt') as stream:
    for line in stream:
        r = json.loads(line)
        cell = grid[r['name'],r['t']]
        key = r['layout'],r['pair'],r['arm']
        assert key not in cell
        cell[key] = r
        ticks += r['ticks']
        stolen += r['stolen']
assert len(grid)==19
print('stolen tick fraction',stolen/ticks)
print('name T layout paired wall 95% | EOF 95% | CPU 95% | stock,test medians ms wall EOF post CPU | peak MiB and ratio')
for (name,t),cell in grid.items():
    n = 4 if name=='wikidata-distinct' else 8
    assert len(cell)==4*n
    for layout in ['D','J','DJ']:
        pairs = [[(cell[l,i,0],cell[l,i,1]) for i in range(n)] for l in layout]
        results = []
        for k in ['wall','last_byte_s','cpu']:
            results.append(interval([mean(z) for z in zip(*(ratios(v,k) for v in pairs))]))
        allpairs = sum(pairs,[])
        for method in ['wall','last_byte_s','post','cpu']:
            for j in [0,1]:
                results.append(round(1000*median(r[method] if method!='post' else r['wall']-r['last_byte_s']
                                                 for r in (p[j] for p in allpairs)),3))
        peak = [max(p[j]['rss_kb'] for p in allpairs)/1024 for j in [0,1]]
        print(name,t,layout,*results,*[round(x,3) for x in peak],round(peak[1]/peak[0],4))
