from collections import defaultdict,Counter
from pathlib import Path
import sys,csv
def rows(p):
    for r in csv.DictReader(open(p),delimiter='\t'):yield {k:int(v) for k,v in r.items()}
base={(r['k'],r['block']):r for r in rows(Path(__file__).with_name('cutsets.tsv')) if (r['k'],r['q'],r['c'],r['ell']) in {(0,16,0,4),(8,4,0,4)}}
tot,peak=defaultdict(Counter),defaultdict(Counter)
for x in rows(sys.argv[1]):
    k=x['k'];c=base[k,x['block']]
    for a,b in [('hot','hot'),('literal','literal'),('commands','stored'),('labels','labels'),('slots','m'),('packets','arcs')]:
        assert x[a]==c[b],(k,x['block'],a,x[a],c[b])
    assert x['pool']==c['frozen']+x['hot']+x['literal']+32*int(x['slots']>0)
    x['fallback']=int(x['units']>65536)
    tot[k].update(x)
    for j in ['units','commands','slots','packets','direct','indirect']:
        peak[k][j]=max(peak[k][j],x[j])
for k,x in tot.items():
    assert x['n']==209706557 and x['block']==431*216
    print(k,dict(x),'peak',dict(peak[k]),'bytes%',round(100*x['direct']/x['n'],3),round(100*x['indirect']/x['n'],3))
