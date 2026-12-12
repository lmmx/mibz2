"""Independent two-table, two-loan verification of the complete program schedule."""
import csv
from collections import defaultdict
D=411431400
a=list(csv.DictReader(open("reorder.tsv"),delimiter="\t"))
w=[];s=[];m=[];n=[];raw=[];at=0
for j,b in enumerate(a*4):
    if len(w)==at:
        for col in (w,s,m,n,raw):col.append(0)
    w[at]+=int(b["work"])
    s[at]+=2*int(b["active"])
    m[at]+=64*((int(b["n"])+15)//16)
    n[at]+=int(b["decoded"])
    raw[at]+=int(b["n"])
    at+=int(raw[at]>=450000)
assert at==932 and len(w)==933 and len(a)==431
for row in csv.DictReader(open("stage.tsv"),delimiter="\t"):
    rate=int(row["rate"]);lane=list(map(int,row["lanes"]));seq=list(map(int,row["seq"]))
    assert sorted(seq)==list(range(10))
    use=[[j for j,v in enumerate(lane) if v==h] for h in range(10)]
    # Explicit writes (first groups striped across all store units).
    setup=[None]*len(w);intervals=defaultdict(list)
    t=0;charges=0
    for h in seq:
        i=use[h][0]
        for u in range(10):
            count=(s[i]+9-u)//10;charges+=count
            intervals[u].append((t,t+count))
        setup[i]=(t,t+(s[i]+9)//10)
        t=setup[i][1]
    head=sum(x[1] for x in setup if x)
    assert head==int(row["open"])
    # Uses can start once both credits and their tables are ready.
    first_end=t
    take=0;idle=0
    finish=[0]*len(w);release=[0]*len(w)
    loc=[0]*10
    for i,h in enumerate(lane):
        j=loc[h];loc[h]+=1
        assert i==use[h][j]
        if j:
            p=use[h][j-1]
            assert setup[i][1]<=finish[p]
        start=finish[p] if j else setup[i][1]
        if j>=2:
            earlier=use[h][j-2]
            assert finish[earlier]<=setup[i][0]
            idle+=max(0,release[earlier]-start);start=max(start,release[earlier])
        finish[i]=start+w[i]
        assert setup[i][1]<=start
        if j+1<len(use[h]):
            upcoming=use[h][j+1]
            f=max(start,first_end)
            setup[upcoming]=(f,f+s[upcoming]);charges+=s[upcoming]
            intervals[h].append(setup[upcoming])
        take=max(take,finish[i])+(n[i]+rate-1)//rate
        release[i]=take
    for h,list0 in intervals.items():
        assert all(y[0]>=x[1] for x,y in zip(list0,list0[1:]))
    assert take==int(row["done"]) and idle==int(row["idle"]) and charges==sum(s)
    if rate==12 and row["span"]=="2" and row["start"]=="0":
        print("stores",charges,"bytes",charges*32,"first ten ready",first_end,
              "start losses",head,"idle",idle,"done",take,"margin",D-take,
              "ms",take/4905000,"peak program and loan",max(m),max(n))
        assert take<=D
print("every store period and readiness, credit, order checked")
