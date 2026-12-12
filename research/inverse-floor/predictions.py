import csv,sys
from collections import Counter,defaultdict
from pathlib import Path
def rows(file):
    for x in csv.DictReader(open(file),delimiter='\t'): yield {k:int(v) for k,v in x.items()}
ref={(x['block'],x['k']):x for x in rows(Path(__file__).with_name("active.tsv"))}
stats=defaultdict(Counter);peak=defaultdict(Counter)
for x in rows(sys.argv[1]):
    k=x['k'];a=ref[x['block'],k]
    assert x['n']==a['n'] and x['m']==a['visits'] and x['arcs']==a['packets']
    assert x['n']-x['frozen']==a['weight']
    assert x['h']<=x['m'] and x['trimmed']<=x['full']
    assert x['bands']==x['arcs']-x['v']+x['cycles']
    assert x['bands']<=x['drops']<=x['h']
    x['B']=x['trimmed']+8*(x['h']+x['bands'])+x['frozen']
    assert x['B']<100*x['n']
    stats[k].update(x)
    for j in ['h','tax','peak','longest','depth','meta']:
        peak[k][j]=max(peak[k][j],x[j])
print('k H tax drops bands max-stack full trim max-len chunks B %H %B %chunks form stack BIT spell walk ms')
for k,x in sorted(stats.items()):
    n=x['n'];assert n==209706557 and x['block']==431*216
    mark=x['h']<=.02*n and x['B']<=.4*n and x['chunks']<=n/16
    print(k,*(x[j] for j in ('h','tax','drops','bands')),peak[k]['peak'],x['full'],x['trimmed'],peak[k]['longest'],x['chunks'],x['B'],*(round(100*x[j]/n,4) for j in ('h','B','chunks')),*(round(1e-6*x[j+'_ns'],2) for j in ('form','stack','bit','spell','follow')), '*' if mark else '')
print('k=32',dict(stats[32]),dict(peak[32]))
