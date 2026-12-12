import csv,sys
from collections import defaultdict
from statistics import median
cells=defaultdict(dict)
for row in csv.DictReader(open(sys.argv[1]),delimiter='\t'):
    workers,mode,rr=(int(row[k]) for k in ('workers','mode','round'))
    assert row['bytes']=='838800784' and row['fold']=='2207528678264994632' and row['groups']=='933'
    assert rr not in cells[workers,mode]
    cells[workers,mode][rr]=(float(row['ms']),float(row['wait_ms']))
assert len(cells)==26
def ratio(a,b):
    return median(x[0]/b[r][0] for r,x in a.items())
print('w mode label median min max wait vs-D vs-sliced vs-full vs-parallel')
print('double ratio = (hash full / closure full) / (hash sliced / closure sliced)')
for (w,m),t in sorted(cells.items()):
    assert set(t)==set(range(1,8))
    cut=1+6*(m>6)
    rule=['anchor','cost','hash'][0 if m==0 else (1 if m<=6 else 2)]
    name=['sliced','live','full','serial','parallel','wire'][(m-1)%6] if m else 'D'
    a=[x[0] for x in t.values()]
    print(w,m,rule+'-'+name,*(round(q,4) for q in [median(a),min(a),max(a),median(x[1] for x in t.values()),*(ratio(t,cells[w,b]) for b in (0,cut,cut+2,cut+4))]))
    if m==12:
        print(w,'double ratio',median(cells[w,9][r][0]*cells[w,1][r][0]/cells[w,3][r][0]/cells[w,7][r][0] for r in t))
