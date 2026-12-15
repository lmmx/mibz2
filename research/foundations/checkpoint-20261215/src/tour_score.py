"""Screen phase medians, all measured trials. No confidence claims."""
from statistics import median
import sys
from collections import defaultdict
for path in sys.argv[1:]:
    d=defaultdict(list)
    for line in open(path):
        c,w,_,key,*v=line.split()
        if key.startswith("c"):continue
        x=[int(a)/1000000 for a in v]
        d[int(key)].append(x[:5]+[sum(x[1:5]),x[5],x[6],x[7],x[8],x[9]])
    print(path,"arm count wall form reduction place seal endpoint traverse spell walk scan decode")
    for key in sorted(d):
        print(key,len(d[key]),*["%.2f"%median(v) for v in zip(*d[key])])

