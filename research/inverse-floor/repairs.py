import sys,csv
from collections import Counter,defaultdict
from pathlib import Path
v=defaultdict(Counter)
s={int(x['block']):int(x['d']) for x in csv.DictReader(open(Path(__file__).with_name('spectrum.tsv')),delimiter='\t') if x['k']=='32'}
for x in csv.DictReader(open(sys.argv[1]),delimiter='\t'):
    x={k:int(t) for k,t in x.items()}
    assert x['dW']==s[x['block']]
    assert x['missing']==x['dW']-x['d']+x['starts']+x['fake']
    assert x['examined']==x['dW']-x['d']+x['roots']
    assert x['fake']<=x['risk']
    v[x['k']].update(x)
print('k d roots mass examined starts risk fake missing work flat+patch examined% raw%')
for k,z in sorted(v.items()):
    assert z['n']==209706557 and z['block']==431*216
    m=z['flat']+32*z['missing']
    print(k,*(z[key] for key in "d roots mass examined starts risk fake missing work".split()),m,
        round(100*z['examined']/z['dW'],3),round(100*m/z['n'],3))
