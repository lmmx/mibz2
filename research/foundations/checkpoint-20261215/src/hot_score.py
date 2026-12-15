"""Sum of per-block medians in ms for interleaved diagnostic."""
import sys
from statistics import median
from collections import defaultdict
for path in sys.argv[1:]:
    d=defaultdict(lambda:defaultdict(list))
    for row in open(path):
        if not row.startswith("P "):continue
        _,ns,r,z,*ticks=row.split()
        v=list(map(int,ticks))
        a=d[int(z)]
        # one sample per arm and per round on each consecutive block
        if int(r)==0:
            block=1+max(a,default=-1)
        else:block=max(a)
        a[block].append(v+[sum(v)])
    print("arm blocks rounds form reduction placement seal full vs-stock-ms wins")
    for z in sorted(d):
        seq=[[median(v)*1e-6 for v in zip(*values)] for values in d[z].values() if values]
        assert len(seq)==233
        if z==0:ref=seq
        print(z,len(seq),max(map(len,d[z].values())),*["%.3f"%sum(v) for v in zip(*seq)],"%.3f"%sum(a[-1]-b[-1] for a,b in zip(seq,ref)),sum(a[-1]<b[-1] for a,b in zip(seq,ref)))

