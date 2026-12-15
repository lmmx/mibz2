"""Exploratory consistency check of all uninstrumented four-worker comparisons."""
from statistics import mean,stdev,median
from math import log,exp,sqrt
from pathlib import Path
g=[]
x=[]
for f in ("paid_cpu4","schedule","pressure"):
    data=[[],[]]
    for row in Path("results/"+f+".txt").read_text().splitlines():
        copies,w,i,arm,ns,b,loans=row.split()
        if w=="4" and not arm.startswith("c"):
            assert int(b)==838800784 and int(loans)==1724
            data[int(arm)].append(int(ns))
    z=[log(b/a) for a,b in zip(*data,strict=True)]
    assert len(z)==16
    print(f,round(exp(mean(z)),5),sum(t<0 for t in z))
    g.extend((l+r)*.5 for l,r in zip(z[::2],z[1::2],strict=True))
    x+=z
assert len(g)==24
d=2.06866*stdev(g)/sqrt(len(g))
print("all 4 workers",round(exp(mean(g)),5),round(exp(mean(g)-d),5),round(exp(mean(g)+d),5),sum(t<0 for t in x),"of",len(x),"median",round(exp(median(x)),5))

