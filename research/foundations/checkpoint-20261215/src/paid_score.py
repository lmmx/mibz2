"""Paired wall-time ratios, two consecutive reversed pairs per cluster."""
import sys,math
from statistics import mean,median,stdev
for path in sys.argv[1:]:
    v=[[],[]]
    order=[]
    for line in open(path):
        cp,n,i,k,t,b,loans=line.split()
        assert int(b)==209700196*int(cp) and int(loans)==431*int(cp)
        if k.startswith("c"):continue
        order.append(k)
        v[int(k)].append(int(t)*1e-6)
    assert all("".join(order[i:i+4]) in ("0110","1001") for i in range(0,len(order),4))
    print(path)
    for i,x in enumerate(v):print(i,"median, geometric mean ms",round(median(x),3),round(math.exp(mean(map(math.log,x))),3))
    z=[math.log(y/x) for x,y in zip(*v,strict=True)]
    print("ratios",*["%.4f"%math.exp(t) for t in z])
    g=[(a+b)/2 for a,b in zip(z[::2],z[1::2],strict=True)]
    e=stdev(g)/math.sqrt(len(g))*{6:2.5706,8:2.3646}[len(g)]
    print("geometric mean and descriptive t interval",*["%.5f"%math.exp(mean(g)+k*e) for k in (0,-1,1)],sum(t<0 for t in z),"of",len(z))

