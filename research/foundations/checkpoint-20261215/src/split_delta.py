"""Paired additive decomposition with robust summaries. Unit is ms/reader."""
import sys
from pathlib import Path
from statistics import mean,median

keys="form reduce place seal front wire walk scan rest slack".split()
for f in sys.argv[1:]:
    rows={}
    for line in Path(f).read_text().splitlines():
        copies,workers,i,arm,*v=line.split()
        if arm.startswith('c'): continue
        workers=int(workers)
        wall,*other,decode,loans=map(int,v)
        wall/=1e6
        vals=other+[decode-sum(other[:7]),workers*wall*1e6-other[7]-decode]
        t=[x*1e-6/workers for x in vals]
        assert abs(sum(t)-wall)<1e-6
        rows.setdefault(int(arm),[]).append([wall]+t)
    print(f)
    for la,ra in [(1,0),(3,2),(6,4),(7,5),(7,2),(11,1),(14,1),(13,1),(15,1),(16,1),(17,1),(18,1),(19,1)]:
        if la not in rows or ra not in rows: continue
        contrasts=[[x-y for x,y in zip(l,r)] for l,r in zip(rows[la],rows[ra])]
        print(la,ra,"wall",*keys)
        print("avg",*["%.3f"%mean(g) for g in zip(*contrasts)])
        print("med",*["%.3f"%median(g) for g in zip(*contrasts)])
        print("wall",*["%.2f"%x[0] for x in contrasts])
        if (la,ra)==(1,0):
            for idx,x in enumerate(contrasts):
                print(idx,*["%.2f"%z for z in x])

