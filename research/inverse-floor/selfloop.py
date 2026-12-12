from collections import Counter
from pathlib import Path
import csv,sys
def rows(p):
    for r in csv.DictReader(open(p),delimiter='\t'):
        yield {k:int(v) for k,v in r.items()}
ref={x['block']:x for x in rows(Path(__file__).with_name('scars.tsv'))}
tot,peak=Counter(),Counter()
for x in rows(sys.argv[1]):
    y=ref.pop(x['block'])
    for a in ('n','starts','edits','end'):
        assert x[a]==y[a],(a,x,y)
    assert x['selfpieces']<=x['issued'] and x['loop']<=x['selfpieces']
    x['span_B']=(x['self']+x['loop'])*12
    for j,v in x.items():peak[j]=max(peak[j],v)
    tot.update(x)
assert not ref and tuple(tot[k] for k in ('n','starts','edits','end'))==(209706557,12030,12029,209700196)
print(dict(tot))
print('peak',dict(peak))
