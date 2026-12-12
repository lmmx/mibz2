import csv
import sys
from statistics import median
d = {}
for r in csv.DictReader(open(sys.argv[1]), delimiter="\t"):
    cell=(int(r['workers']),r['direct']=='true',r['group']=='true')
    d.setdefault(cell, {})[int(r['round'])]=(float(r['ms']),float(r['wait_ms']))
for (w,dr,g),z in sorted(d.items()):
    assert set(z)==set(range(1,8))
    base=d[w,False,False]
    print(w,int(dr),int(g),*[round(x,4) for x in (median(t for t,_ in z.values()), median(q for _,q in z.values()),median(t-q for t,q in z.values()),median(t/base[r][0] for r,(t,_) in z.items()))])
