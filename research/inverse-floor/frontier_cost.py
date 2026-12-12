import csv
from fractions import Fraction
from collections import defaultdict
from tolls import read
s=read("membrane")
blind={(x["h"],x["i"]):x for x in read("avoidance") if x["split"]}
rows={(x["h"],x["i"],x["p"]):x for x in s}
out=open("frontier_cost.tsv","w")
print("h target min penalty max discarded budget policy".replace(" ","\t"),file=out)
for h in [1,8]:
    steps=[];initial=0;count=0
    cost=defaultdict(int)
    for i in range(431):
        b=blind[h,i];q=[]
        initial+=b["initial"];count+=b["cuts"]
        for e in range(8):
            r=rows[h,i,2**e]
            point=(r["removed"],-r["cuts"],e)
            assert r["dual"]==point[0]-point[1]*(2**e)
            cost[2**e]+=r["dual"]
            if q and q[-1][:2]==point[:2]:continue
            q.append(point)
        if q[-1][1]:q.append((b["initial"]-b["strong"],0,8))
        old=None
        for (l,a,_),(r,z,e) in zip(q,q[1:]):
            assert l<r and a<z
            m=Fraction(r-l,z-a)
            assert old is None or old<=m
            old=m;steps.append((m,i,e,r-l,z-a))
    steps.sort()
    for t in (999,990,975,950,900,800,700,500):
        lim=initial*(1000-t)//1000
        lower,p=max((0,0),max(((c-lim+k-1)//k,k) for k,c in cost.items()))
        cuts=count;charge=0;policy=[0]*431;blocked=set()
        for _,i,e,w,win in steps:
            if i in blocked:continue
            if charge+w>lim:
                blocked.add(i);continue
            policy[i]=e;charge+=w;cuts-=win
        moves=used=0
        for i,e in enumerate(policy):
            if e==8:
                b=blind[h,i];moves+=b["initial"]-b["strong"]
            else:
                r=rows[h,i,2**e];moves+=r["removed"];used+=r["cuts"]
        assert moves==charge<=lim and used==cuts>=lower
        print(h,t,lower,p,cuts,moves,lim,''.join(map(str,policy)),file=out,sep="\t")
        print(h,t,lower,p,cuts,moves,lim)
