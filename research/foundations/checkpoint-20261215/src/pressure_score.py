"""Matched comparisons within a fixed four-CPU allocation."""
from collections import defaultdict
from statistics import median,stdev,mean
import sys,math
def table(d):
    for k,a in sorted(d.items()):
        print(k,"n",len(a),"wall, form, reduce, traverse, spell" if len(a[0])>1 else "wall",*[round(median(z),3) for z in zip(*a)])

def paired(d,left,right,idx=0):
    z=[math.log(x[idx]/y[idx]) for x,y in zip(d[left],d[right],strict=True)]
    u=[(x+y)/2 for x,y in zip(z[::2],z[1::2],strict=True)]
    t={3:4.3027,6:2.5706,8:2.3646}[len(u)]
    h=t*stdev(u)/math.sqrt(len(u))
    print(left,right,idx,"ratio, interval, wins",*[round(math.exp(mean(z)+c*h),5) for c in (0,-1,1)],sum(x<0 for x in z))

for path in sys.argv[1:]:
    d=defaultdict(list)
    for line in open(path):
        copies,workers,i,z,wall,*v=line.split()
        if z.startswith("c"):continue
        if "pressure" in path:
            assert v==["838800784","1724"]
            d[workers+z].append([int(wall)/1e6])
        else:
            assert int(v[0])==431*int(copies)
            d[z].append([int(wall)/1e6]+[int(v[j])/1e6 for j in (1,2,5,6)])
    print(path)
    table(d)
    if "pressure" in path:
        for l,r in [("50","40"),("51","41"),("41","40"),("51","50"),("51","40")]:
            paired(d,l,r)
    else:
        for m in sorted(set(d)-{"0"}):
            paired(d,m,"0")
            if m!="1":paired(d,m,"1",4)

