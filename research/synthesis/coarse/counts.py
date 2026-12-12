import csv,sys
from collections import defaultdict,Counter
d=defaultdict(Counter)
rows=list(csv.DictReader(open(sys.argv[1])))
blocks=sorted({int(r["block"])for r in rows})
assert len(blocks)==233 and len(rows)==233*12
for row in rows:
    i,f,k=[int(row.pop(v))for v in ('block','kind','cap')]
    z={c:int(j)for c,j in row.items()}
    assert z['unknown']>=z['stable']>=z['atom']==z['d1']>=z['d2']==z['dual']>=z['d3']>=z['d4']
    assert z['lines']<=z['unknown'] and z['buckets']<=z['next']<=z['unknown']
    for label in ('all','held' if i>=blocks[117] else 'fit'):
        d[label,f,k].update(z)
print('group kind cap',*z.keys())
for label in ('all','held','fit'):
    for key,v in sorted(d.items()):
        if key[0]==label: print(*key,*(v[c]for c in z))
