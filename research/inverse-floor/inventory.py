import csv
from collections import defaultdict
from statistics import median
g=defaultdict(list)
with open('inventory.tsv')as f:
    for r in csv.DictReader(f,delimiter='\t'):
        v={k:int(x)for k,x in r.items()}
        g[v['condition'],v['k']].append(v)
assert len(g)==42
print('family k all with_nonempty_incoming_gap_suffix disjoint grouped min med max blocks')
for(c,k),rows in sorted(g.items()):
    assert len(rows)==233
    a=[r['groups']for r in rows]
    print(['any','lengths','spelling'][c],k,
          *[sum(x[v]for x in rows)for v in ('available','nonempty','accepted','groups')],
          min(a),median(a),max(a),sum(y>0 for y in a))
