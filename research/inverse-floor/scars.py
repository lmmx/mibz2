from collections import Counter
from pathlib import Path
import csv,sys
def rows(p):
    for r in csv.DictReader(open(p),delimiter='\t'):
        yield {k:int(v) for k,v in r.items()}
ref={x['block']:x for x in rows(Path(__file__).with_name('projections.tsv')) if x['k']==8}
tot=Counter()
for x in rows(sys.argv[1]):
    y=ref.pop(x['block'])
    for a,b in [('n','n'),('starts','equal'),('edits','true'),('order','m')]:
        assert x[a]==y[b],(a,b,x,y)
    tot.update(x)
assert not ref and tuple(tot[k] for k in ('n','starts','edits','end','order'))==(209706557,12030,12029,209700196,84205)
print(dict(tot))
print('actual starts percent',round(100*tot['starts']/tot['n'],6),'bytes at 8 per expanded tag',8*tot['starts'],'at 8 per accepted',8*tot['edits'])
