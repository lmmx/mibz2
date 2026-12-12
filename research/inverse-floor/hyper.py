from fractions import Fraction
from tolls import read
from collections import Counter,defaultdict
r=read("hyper");b=read("avoidance")
assert len(r)==431*8
sums=defaultdict(Counter)
for x in r:
    sums[x["p"]].update(x)
    ref=b[x["i"]*10+5]
    if x["p"]==1:assert x["mixed"]==ref["mixed"] and x["cuts"]==ref["cuts"] and x["loss"]==0
    assert x["start"]==ref["initial"] and x["loss"]+x["mixed"]*x["p"]==x["dual"]
    assert x["dual"]<=x["start"]-ref["strong"]
print("price moved mixed splits dual")
for k,v in sums.items():print(k,v["loss"],v["mixed"],v["cuts"],v["dual"])
steps=[]
for i in range(431):
    q=[]
    for j in range(8):
        x=r[i*8+j]
        if q and q[-1][:2]==(x["loss"],x["mixed"]):continue
        q.append((x["loss"],x["mixed"],j))
    for (m,y,_),(n,z,j) in zip(q,q[1:]):
        assert m<n and y>z
        steps.append((Fraction(n-m,y-z),i,j))
steps.sort()
with open("hyper_choices.tsv","w") as f:
    print("target","p","minimum","attained","moved","splits","policy",sep="\t",file=f)
    for t in (999,990,975,950,900,800):
        maxloss=sums[1]["start"]*(1000-t)//1000
        lb,p=max(((v["dual"]-maxloss+k-1)//k,k) for k,v in sums.items())
        lb=max(0,lb)
        opt=[0]*431;stop=set();used=0
        for _,i,j in steps:
            if i in stop:continue
            cost=r[i*8+j]["loss"]-r[i*8+opt[i]]["loss"]
            if used+cost>maxloss:stop.add(i)
            else:opt[i]=j;used+=cost
        counts=Counter()
        for i,m in enumerate(opt):counts.update(r[i*8+m])
        assert used==counts["loss"]<=maxloss and counts["mixed"]>=lb
        row=t,p,lb,counts["mixed"],used,counts["cuts"]
        print(*row)
        print(*row,''.join(map(str,opt)),sep="\t",file=f)
