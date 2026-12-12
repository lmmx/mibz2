from collections import Counter,defaultdict
from pathlib import Path
import csv,sys
def rows(path):
    for q in csv.DictReader(open(path),delimiter='\t'):
        yield {k:int(v) for k,v in q.items()}
source={(x['block'],x['k']):x for x in rows(Path(__file__).with_name('predictions.tsv'))}
table={}
for x in rows(sys.argv[1]):
    a=x['block'],x['k'];i=x['step']
    if i==1:
        r=source[a]
        for j,h in [('m','h'),('tax','tax'),('cycles','cycles'),('bands','bands'),('eruns','drops'),('stack','peak'),('maxpath','depth'),('chunks','chunks')]:
            assert x[j]==r[h],(a,j,x[j],r[h])
    assert x['runs']<=x['eruns']+x['switches'] and x['arcs']<=x['bands']+x['switches']
    assert x['slices']<=x['bands']+2*x['eruns']
    assert x['runs']<=x['m'] and x['arcs']<=x['runs']
    table[a,i]=x
print("order step vertices arcs runs slots %n R/R0 cycle-tax spell chunks bytes %n defaults ms build cum_ms maxmem")
for k in [1,4,8,16,32]:
    cumulative=0
    for i in range(1,9):
        v=Counter()
        pm=0
        for b in range(1,432):
            a=b,k
            if (a,i) in table:x=table[a,i]
            else:
                x=table[a,i-1].copy()
                assert x['m']==(x['m0'] if i==2 else table[a,i-2]['m'])
                for p in 'build_ns spell_ns search slices switches'.split():x[p]=0
                table[a,i]=x
            v.update(x);pm=max(pm,x['tmp']+x['graphs'])
        assert v['n']==209706557
        cumulative+=v['build_ns']
        passes=v['m']<=.005*v['n'] and v['runs']<=1.25*v['r0'] and v['ledger']<=.5*v['n']
        if i in (1,2,4,8) or k==32:
            print(k,i,*(v[p] for p in 'v arcs runs m'.split()),round(100*v['m']/v['n'],4),round(v['runs']/v['r0'],3),*(v[p] for p in 'tax spell chunks ledger'.split()),round(100*v['ledger']/v['n'],4),v['defaults'],round(v['build_ns']*1e-6,1),round(cumulative*1e-6,1),pm,'*' if passes else '')
        if k==32 and i==4:print('K32 fourth',dict(v))
