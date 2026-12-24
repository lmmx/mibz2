import csv
from collections import Counter
from pathlib import Path
from price import screen

def counts(group):
    c=Counter()
    arr=[]
    for row in csv.DictReader(open(f'E2/counts-{group}.csv')):
        a={k:int(v) for k,v in row.items()}
        arr.append(a)
        c.update(a)
    for k in ('space','max_probes'):
        c[k]=max(a[k] for a in arr)
    assert c['advanced']+c['descend']+c['copies']==c['inspected']
    print(group,dict(c))
    return c
if __name__=='__main__':
    c=counts('train')+counts('test')
    counts('c00')
    counts('c07')
    del c['space'], c['max_probes'], c['id']
    print('primary',dict(c))
    for q in (1.33,4.45):
        for p in (1.33,4.45):
            a=(c['units']*.86+c['wide']*1.33+(c['bands']+c['factors'])*2*q+c['inspected']*p+c['factors']*0.52+c['H']*.095)/1e6
            screen(c,f'rank+field @{q}, clip @{p}',a,32.64543)
    print('GB payload, decimal, model, counts complete records including newly populated records, index revisited for installs, copy read, queries. Omits RLE records, headers, exits from clips, cache lines, allocator, resets and terms reused later.')
    print((c['wide']*16 + c['units']*4 + c['intervals']*16+c['n']*.25+ (c['bands']+c['factors'])*24 +c['factors']*(24+4+4)+c['bands']*20+c['inspected']*24+2*c['H']-(c['factors']-c['copies']))/1e9)
