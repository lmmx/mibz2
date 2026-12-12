"""Count the telescoping graph and all exceptional packets, including retired circuits."""
import csv
import sys
from collections import Counter, defaultdict
from pathlib import Path
def load(path):
    with open(path) as f:return [{k:int(v) for k,v in d.items()} for d in csv.DictReader(f,delimiter="\t")]
rows=load(sys.argv[1])
prior=load(Path(__file__).with_name("spectrum.tsv"))
check={(x['block'],x['k']):x['d'] for x in prior}
stats=defaultdict(Counter)
peak=defaultdict(Counter)
for x in rows:
    k=x['k']
    assert x['d']==check.get((x['block'],k),x['d'])
    assert x['packets']<=2*(x['plus']-x['d'])
    assert x['weight']<=x['n']
    assert x['parts']==x['traced']
    x['extra']=x['n']-x['weight']
    x['paid_bytes']=x['spell']+x['extra']+4*x['visits']
    stats[k].update(x)
    for key in ['graph_B','dag_B','bridge_B','longest','visits','packets','spell']:
        peak[k][key]=max(peak[k][key],x[key])
print('depth d distinct active m packets runs spell extra B_control %m %B cuts scans nodes build_ms')
cum=Counter()
passes=[]
for k in range(33):
    x=stats[k]
    n=x['n']
    assert n==209706557 and x['block']==431*216
    cum.update(x)
    assert cum['packets']<=2*(x['plus']-431)
    assert cum['parts']<=3*(x['plus']-431)
    assert cum['scanned']<=x['r']*20+cum['children']
    f=x['visits']/n
    h=x['paid_bytes']/n
    if f<=.08 and h<=.45:passes.append(k)
    if k<5 or k%4==0 or (passes and k==passes[0]):
        print(k,*(x[j] for j in 'd plus active visits packets runs spell extra paid_bytes'.split()),
            round(100*f,4),round(100*h,4),*(cum[j] for j in ('parts','scanned','nodes')),round(cum['build_ns']*1e-6,1))
print('passing',passes)
print('K=32 totals',dict(stats[32]))
print('K=32 peaks',dict(peak[32]))
