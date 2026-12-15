"""Descriptive paired VM diagnostics. Two reverse-order passes in one cluster."""
import math
import sys
from statistics import median, mean, stdev
from pathlib import Path

cols="wall form reduce place seal front wire walk scan decode rest slack end tail".split()
def read(data):
    runs={}
    for line in Path(data).read_text().splitlines():
        copies,workers,i,method,*vals=line.split()
        if method.startswith("c"):continue
        arm=int(method)
        assert int(vals.pop())==int(copies)*431
        v=[int(k)/1e6 for k in vals]
        v+=[v[9]-sum(v[1:8]),int(workers)*v[0]-sum(v[8:10]),sum(v[1:5]),v[3]+v[4]+v[7]]
        runs.setdefault(arm,[]).append(dict(zip(cols,v,strict=True)))
    assert len(set(map(len,runs.values())))==1
    return runs

def compare(a,b,col):
    z=[math.log(l[col]/r[col]) for l,r in zip(a,b,strict=True)]
    u=[(x+y)*.5 for x,y in zip(z[::2],z[1::2],strict=True)]
    m=mean(u)
    e=stdev(u)/math.sqrt(len(u))*{4:3.1825,5:2.7765,6:2.5706,7:2.4469,8:2.3646,9:2.306,10:2.2622,12:2.201,16:2.1315}[len(u)]
    return "%.3f[%.3f,%.3f]"%tuple(math.exp(k) for k in [m,m-e,m+e])

for data in sys.argv[1:]:
    runs=read(data)
    print(data,len(next(iter(runs.values()))))
    print("median",*cols)
    for arm in sorted(runs):print(arm,*["%.2f"%median(x[col] for x in runs[arm]) for col in cols])
    comp=[(1,0),(2,1),(3,2),(5,4),(7,6),(6,4),(7,5),(4,2),(6,2),(7,2),(7,0)]
    for m in runs:
        if m>=8:comp.extend([(m,1),(m,2),(m,0),(m,m-1)])
    for left,right in dict.fromkeys(comp):
        if left not in runs or right not in runs:continue
        print("%d/%d"%(left,right)," ".join(c+" "+compare(runs[left],runs[right],c) for c in "form reduce place seal end walk tail scan rest wall".split()))

