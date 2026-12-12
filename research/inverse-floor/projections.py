from collections import Counter,defaultdict
from pathlib import Path
import csv,sys
def rows(f):
    for x in csv.DictReader(open(f),delimiter='\t'):
        yield {k:int(v) for k,v in x.items()}
s=defaultdict(Counter);peak=defaultdict(Counter)
for x in rows(sys.argv[1]):
    assert x['active']+x['frozen']==x['sites']
    assert x['sites']>=x['equal']>=x['true']
    if x['m']:assert x['shift']<x['first']
    k=x['k']
    s[k].update(x)
    for j in ['m','packets','active','longest','first','shift']:
        peak[k][j]=max(x[j],peak[k][j])
assert s.keys()=={0,8}
for k,x in s.items():
    assert (x['n'],x['block'],x['sites'],x['equal'],x['true'])==(209706557,431*216,42981,12030,12029)
    print(k,'Q3 %',round(100*x['sites']/x['n'],5),dict(x),'peak',dict(peak[k]))
