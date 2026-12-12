import csv,sys
from pathlib import Path
from collections import Counter,defaultdict
def rows(path):
    with open(path) as f:
        for x in csv.DictReader(f,delimiter='\t'):yield {k:int(v) for k,v in x.items()}
def prior(name):
    return {(x['block'],x['k']):x for x in rows(Path(__file__).with_name(name))}
u=prior('active.tsv'); t=prior('spectrum.tsv')
stats=defaultdict(Counter)
peak=Counter()
for x in rows(sys.argv[1]):
    b=x['block'];k=x['k']
    a=u[b,k]
    assert x['d']==a['d'] and x['next']==a['plus']
    assert x['ls']==a['active'] and x['left_mass']==a['visits']
    assert x['edges']==x['v']+x['next']-x['d']
    if k>0:
        assert x['endpoints']<=6*(x['d']-u[b,k-1]['d'])
        assert x['parts']==x['endpoints']+x['next']-x['d']
        x['pairs']=x['parts']-x['continued']
    if x['store']:
        r=t[b,k+1];assert x['store']==r['flat'] and x['trails']==r['trails']
    x['charge']=4*x['m']+8*(x['edges']+x['closed'])+x['next']
    stats[k].update(x)
    for name in ['graph_B','work_B','m','edges','charge']:
        peak[name]=max(peak[name],x[name])
    peak['both']=max(peak['both'],x['graph_B']+x['work_B'])
print('k d next j arcs m %m %B transition pairs scans joins ms | actual fragments and trails, read_ms store_ms')
z=Counter()
for k in range(32):
    x=stats[k]; assert x['block']==431*216 and x['n']==209706557
    z.update(x)
    assert z['parts']<=7*x['next']
    if k<=5 or k%4==3:
        print(k,*(x[i] for i in ['d','next','v','edges','m']),*(round(100*x[t]/x['n'],4) for t in ['m','charge']),*(z[i] for i in ['parts','pairs','scan','joins']),round(1e-6*z['build_ns'],1),'|',x['fragments'],x['trails'],round(1e-6*x['read_ns'],1),round(1e-6*x['store_ns'],1))
print('final',dict(x))
print('peak occupied before capacity and allocator',dict(peak))
print('cumulative pair count over d32',z['pairs']/x['next'],'joint layers',z['both'],z['double_mass'])
