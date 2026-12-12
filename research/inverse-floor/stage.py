import csv
from tolls import read
from last import D,lower
from collections import deque
K=10

def requests():
    a=read("reorder")
    w=n=raw=s=slots=0
    for b in a*4:
        raw+=b['n'];n+=b["decoded"];w+=b['work'];s+=b['active']*2
        slots+=((b["n"]+15)//16)*64
        if raw>=450000:
            yield (w,n,s,slots)
            w=n=s=raw=slots=0
    if raw:yield (w,n,s,slots)

def dispatch(g,order,d,first):
    credits=[deque([0,0]) for _ in range(K)]
    e=first.copy()
    take=0;idle=0
    for i,(w,n,s,_) in enumerate(g):
        k=order[i]
        start=max(e[k],credits[k].popleft())
        idle+=start-e[k];e[k]=start+w
        take=max(take,e[k])+(n+d-1)//d;credits[k].append(take)
    return take,idle

def assigned(g,d,span,startup):
    a=[r[:2] for r in g]
    lo,at,t=lower(a,d)
    w=[x[0] for x in g]
    end=[0]*K;ass=[0]*len(a)
    for i in range(len(a)-2,-1,-1):
        k=end.index(min(end));ass[i]=k
        end[k]=max(end[k],t[i])+w[i]
    ass[-1]=ass[-2]
    first=[ass.index(j) for j in range(K)]
    idx=list(range(K))
    if startup==0:idx.sort(key=lambda k:first[k])
    if startup==1:idx.sort(key=lambda k:g[first[k]][2])
    if startup==2:idx.sort(key=lambda k:-end[k])
    if startup==3:idx.sort(key=lambda k:-first[k])
    delay=[0]*K;elapsed=0
    for k in idx:
        elapsed+=(g[first[k]][2]+K-1)//K
        delay[k]=elapsed;end[k]+=elapsed
    assert elapsed<min(w[:-1])
    steps=0
    for _ in range(64):
        best=0
        for i in range(max(first)+1,at):
            k=ass[i]
            for j in range(i+1,min(at,i+span+1)):
                r=ass[j];delta=w[i]-w[j]
                gain=delta*(end[k]-end[r]-delta)
                if gain>best:best=gain;pair=i,j
        if not best:break
        i,j=pair;k,r=ass[i],ass[j];delta=w[i]-w[j]
        end[k]-=delta;end[r]+=delta
        ass[i],ass[j]=r,k
        steps+=1
    last,idle=dispatch(g,ass,d,delay)
    return last,idle,sum(delay),max(end)-lo,steps,idx,ass

if __name__=="__main__":
    g=list(requests())
    print("groups",len(g),"max provision",max(x[3] for x in g),"output peak",max(x[1] for x in g),
          "deposits",sum(x[2] for x in g),"max stores",max(x[2] for x in g),
          "min large service",min(x[0] for x in g[:-1]))
    with open("stage.tsv","w") as out:
        print("rate","span","start","done","idle","open","over","moves","seq","lanes",sep="\t",file=out)
        for d in [12,13]:
            for s in [1,2,3,4,5,6]:
                for method in range(4):
                    done,idle,opening,over,moves,seq,ass=assigned(g,d,s,method)
                    print(d,s,method,D-done,idle,opening,moves)
                    print(d,s,method,done,idle,opening,over,moves,"".join(map(str,seq)),
                          "".join(map(str,ass)),sep="\t",file=out)
