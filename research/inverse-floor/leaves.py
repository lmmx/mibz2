from collections import defaultdict,Counter
from pathlib import Path
import csv,sys
def rows(p):
    for r in csv.DictReader(open(p),delimiter='\t'):
        yield {k:int(v) for k,v in r.items()}
ref={x['block']:x for x in rows(Path(__file__).with_name('scars.tsv'))}
tot=defaultdict(Counter)
for x in rows(sys.argv[1]):
    y=ref[x['block']]
    assert x['n']==y['n'] and x['order']==y['order']
    assert x['tags']==(y['starts'] if x['order'] else 0)
    assert x['bytes']==x['body']+x['header']+8*(x['tags']+x['order']+x['labels'])
    tot[x['d']].update(x)
for k,c in tot.items():
    assert c['block']==431*216 and c['n']==209706557
    print(k,dict(c),round(100*c['bytes']/c['n'],3))
print('total B',sum(c['bytes'] for c in tot.values()))
