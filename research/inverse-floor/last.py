from itertools import accumulate
from collections import deque
from heapq import nlargest
import csv
D=411431400
def data(v):
    a=list(csv.DictReader(open(["room","carrier"][v]+".tsv"),delimiter="\t"))
    assert len(a)==431
    n=w=0
    for x in a*4:
        n+=int(x["decoded"]);w+=int(x["work"])
        if n>=450000:
            yield w,n
            n=w=0
    if n:yield w,n

def lower(a,d,k=10):
    w,n=zip(*a)
    c=[(b+d-1)//d if d else 0 for b in n]
    t=list(accumulate(c[::-1]))[::-1]
    offers=[x+y for x,y in zip(w,t)]
    # For every possible first index of the last k jobs in the
    # subset, all earlier jobs can be admitted at their full cost.
    top=[];prefix=sum(w);best=(0,None)
    for i in range(len(w)-1,-1,-1):
        prefix-=w[i]
        top=nlargest(k,top+[offers[i]])
        if len(top)==k:
            best=max(best,(prefix+sum(top),i))
    value=max((best[0]+k-1)//k,max(offers))
    return value,best[1],t

def check(a,ass,d):
    assert len(a)==len(ass)
    free=[deque([0,0]) for j in range(10)]
    lane=[0]*10
    take=0;idle=0
    for (w,n),k in zip(a,ass):
        start=max(lane[k],free[k].popleft())
        idle+=start-lane[k]
        lane[k]=start+w
        take=max(lane[k],take)+((n+d-1)//d if d else 0)
        free[k].append(take)
    assert sum(lane)==idle+sum(w for w,_ in a)
    return take,max(lane),idle

if __name__=="__main__":
    for v in range(2):
        a=list(data(v))
        assert len(a)==933 and sum(n for _,n in a)==838800784
        print(v,"B required-ticks first-of-last-10 slack ticks")
        for d in range(4,21):
            b,i,_=lower(a,d)
            print(d,b,i,D-b)
    for line in csv.DictReader(open("handoff.tsv"),delimiter="\t"):
        v=int(line["mode"]);d=int(line["B"])
        a=list(data(v));z=check(a,list(map(int,line["assignment"])),d)
        assert z==tuple(int(line["opt_"+s]) for s in ["done","send","idle"])
        assert z[0]>=lower(a,d)[0]
    print("every submitted schedule checked")
