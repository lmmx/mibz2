import csv
from collections import defaultdict
for file,keys,maximum in [('ar_export',['forward'],['capacity']),('history',['d','min'],['phase','gap','len','inflated_gap'])]:
    t=defaultdict(list)
    for x in csv.DictReader(open(file+'.tsv'),delimiter='\t'):t[tuple(x[k] for k in keys)].append(x)
    for g,v in t.items():
        assert len(v)==431
        z={k:(max if k in maximum else sum)(int(r[k]) for r in v) for k in v[0] if k not in keys and k!='block'}
        if file=='ar_export':print(*g,z);continue
        pair=z['seed']+8*(z['moves']+431)
        if g==('0','4'):print('h min seed dummies moves phase gap len wide cmd32 B32 cmd64 B64 pairB compile_ms')
        print(*g,*(z[k] for k in ['seed','dummies','moves','phase','gap','len','wide','cmd32']),
           z['seed']+4*z['cmd32'],z['cmd64'],z['seed']+4*z['cmd64'],pair,round(z['compile_ns']/1e6,2))
        if g==('0','16'):print('protect_ms',z['protect_ns']/1e6,'counts',z['counts'],'components',z['loops'])
