"""Rebuild actual intervals by event order. No helper from either solver."""
import csv,sys
from heapq import heappop,heappush
D=411431400
for z in csv.DictReader(open("reverse.tsv" if len(sys.argv)==1 else sys.argv[1]),delimiter="\t"):
    v=int(z["v"]);rate=int(z["B"]);arm=["room","carrier","reorder","rootservice"][v]
    by=list(csv.DictReader(open(arm+".tsv"),delimiter="\t"))
    groups=[];w=0;raw=0;n=0
    for i,r in enumerate(by*4):
        w+=int(r["work"]);raw+=int(r["n"]);n+=int(r["decoded"])
        assert (raw>=450000)==(n>=450000)
        if raw>=450000 or i==4*431-1:
            groups.append((w,n));n=w=raw=0
    assert len(groups)==len(z["assignment"])==933
    assert groups[-1]==(84 if v==3 else 80,60)
    per=[[] for _ in range(10)]
    for i,j in enumerate(z["assignment"]):per[int(j)].append(i)
    ends=[0]*10;credit=[2]*10;running=[False]*10
    arrived=set();events=[];q=0
    number=[0]*10
    reader=False;last=0;idle=0
    def start(k,t):
        global idle
        if not running[k] and credit[k] and number[k]<len(per[k]):
            running[k]=True;credit[k]-=1
            idle+=t-ends[k]
            u=per[k][number[k]];number[k]+=1
            heappush(events,(t+groups[u][0],u,False))
    for k in range(10):start(k,0)
    while events:
        now,i,read=heappop(events);k=int(z["assignment"][i])
        if read:
            assert reader and i==q and credit[k]<2
            credit[k]+=1;reader=False;q+=1;last=now
        else:
            assert running[k] and i not in arrived
            running[k]=False;ends[k]=now;arrived.add(i)
        start(k,now)
        if not reader and q in arrived:
            reader=True
            heappush(events,(now+(groups[q][1]+rate-1)//rate,q,True))
    assert q==933 and all(x==2 for x in credit)
    assert (last,max(ends),idle)==tuple(int(z[k]) for k in ["done","send","idle"])
    if v==3 and rate==3 and int(z["width"])==2:
        assert idle==0 and last<=D and (sum(n for _,n in groups)+1)//2>D
        print(arm,rate,"B/tick, done",last,"slack",D-last,"ms",last/4905000)
    if (v<2 and int(z["width"])==4) or (v==2 and int(z["width"])==2 and rate==11):
        assert idle==0 and last<=D
        print(arm,rate,"B/tick, done",last,"slack",D-last,"ms",last/4905000)
        # Direct certificate for the ten last substantial groups.
        for b in [rate-1,rate]:
            total=sum(w for w,n in groups[:-1]);left=10*D-total
            tails=sum((n+b-1)//b*min(i+1,10) for i,(w,n) in enumerate(groups[-11:]))
            whole=(total+tails+9)//10
            print(arm,b,"work",total,"allowed",left,"tail",tails,"min",whole,
                  "min_ms",whole/4905000,"margin",D-whole)
            assert (b==rate)==(tails<=left)
print("all interval, ordering and credit conditions satisfied")
