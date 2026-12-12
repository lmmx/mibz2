import csv,sys
from collections import Counter,defaultdict
tot=defaultdict(Counter);peak=Counter()
names=['first','last','hash3','raw','decoded']
for row in csv.DictReader(open(sys.argv[1]),delimiter='\t'):
    r={k:int(v) for k,v in row.items()}
    a=r['k'],r['rule']
    if r['valid']:
        assert r['n']==r['weighted']+r['extra']
        r['charge']=r['extra']+r['decoded']+8*r['arcs']+4*r['m']
        r['input']=r['charge']-r['decoded']+r['raw']
        r['supported']=r['n']
        r['actually']=r['n']-r['extra']
        peak[a]=max(peak[a],r['max'])
    else:r['charge']=r['input']=r['n']
    tot[a].update(r)
print("k rule valid miss mass coverage% act% raw decoded uses codes chunk price% input% price ns_to_ms peak")
for a,x in sorted(tot.items()):
    k,v=a
    if len(sys.argv)==2:assert x['block']==431*216 and x['n']==209706557
    print(k,names[v],x['valid'],x['unhit'] if v==2 else x['missing'],x['mass'],
        *(round(x[t]/x['n']*100,4) for t in ('supported','actually')),
        *(x[j] for j in ('raw','decoded','uses','codes','chunk_dec')),
        *(round(x[t]/x['n']*100,4) for t in ('charge','input')),
        x['charge'],round(x['choose_ns']*1e-6,2),peak[a])
print('K=32 closure',dict(tot[32,4]))
