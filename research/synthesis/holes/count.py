import csv,sys
from collections import defaultdict
a=defaultdict(lambda:defaultdict(int))
with open(sys.argv[1]) as f:
    for row in csv.DictReader(f):
        d=a[int(row.pop('mode')),int(row.pop('route'))]
        if not d:
            assert int(row['block'])==0
        row.pop('block')
        for k,v in row.items():
            if k in ('peak','maxbytes'):d[k]=max(d[k],int(v))
            else:d[k]+=int(v)
print('mode arm',*d)
assert len(a)==12
for i in sorted(a):
    d=a[i]
    assert d['push']+d['immediate']==d['request']
    if i[1]==2:assert d['push']==d['patches']+d['lanes']
    print(*i,*d.values())
