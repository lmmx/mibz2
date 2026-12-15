"""Per-phase sum of per-block medians, in milliseconds."""
from collections import defaultdict
from statistics import median
import sys
for filename in sys.argv[1:]:
    print(filename,"setup, reduction, release, seal")
    rows=defaultdict(dict)
    for line in open(filename):
        block,trial,arm,*times=map(int,line.split())
        assert len(times)==4
        rows[arm,block][trial]=times
    n=len(rows[0,0])
    for a,name in enumerate(["stock","paired","pop"]):
        times=[]
        for b in range(233):
            parts=rows[a,b]
            assert sorted(parts)==list(range(1,n+1))
            times.append([median(col) for col in zip(*parts.values())])
        print(name,*(round(sum(x)/1e6,3) for x in zip(*times)))
