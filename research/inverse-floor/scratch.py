import sys,csv
from collections import defaultdict
from statistics import median
x=defaultdict(dict)
for r in csv.DictReader(open(sys.argv[1]),delimiter='\t'):
    assert r['bytes']=='838800784' and r['fold']=='2207528678264994632' and r['groups']=='933'
    x[int(r['workers']),int(r['mode'])][int(r['round'])]=float(r['ms'])
assert len(x)==22
print("workers mode before after paired vs-D wins")
for w in [0,3]:
    for m in [5,6,8,11,12]:
        d,a,b=(x[w,j] for j in (0,m,m+12))
        assert len(a)==len(b)==len(d)==7
        print(w,m,median(a.values()),median(b.values()),round(median(b[r]/a[r] for r in a),5),round(median(b[r]/d[r] for r in a),5),sum(b[r]<a[r] for r in a))
