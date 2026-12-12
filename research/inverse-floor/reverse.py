"""Equalize reverse loads using the last ten full groups as deadlines."""
from last import data,lower,check,D

def assign(a,d,span):
    lo,start,t=lower(a,d)
    assert start==len(a)-11 and a[-1][1]<450000
    w=[x for x,_ in a]
    end=[0]*10;ass=[0]*len(a);last=[None]*10
    for i in range(len(a)-2,-1,-1):
        k=end.index(min(end));ass[i]=k
        if not end[k]:
            end[k]=t[i]
            last[k]=i
        assert end[k]>=t[i]
        end[k]+=w[i]
    ass[-1]=ass[-2]
    assert sorted(last)==list(range(start,start+10))
    steps=0
    for q in range(64):
        best=0
        for i in range(start):
            k=ass[i]
            for j in range(i+1,min(start,i+span+1)):
                r=ass[j]
                delta=w[i]-w[j]
                gain=delta*(end[k]-end[r]-delta)
                if gain>best:best=gain;pair=i,j
        if not best:break
        i,j=pair;k,r=ass[i],ass[j];delta=w[i]-w[j]
        end[k]-=delta;end[r]+=delta
        ass[i],ass[j]=r,k
        steps+=1
    done,send,idle=check(a,ass,d)
    return done,send,idle,max(end)-lo,steps,ass

if __name__=="__main__":
    with open("reverse.tsv","w") as out:
        print("v","B","width","done","send","idle","gap","moves","assignment",sep="\t",file=out)
        for v,d in [(0,7),(1,14)]:
            a=list(data(v))
            for s in [4,8,12,16,24,32,64,128]:
                done,send,idle,gap,moves,ass=assign(a,d,s)
                print(v,d,s,done,send,idle,gap,moves,''.join(map(str,ass)),sep="\t",file=out,flush=True)
                print(v,d,s,"slack",D-done,"idle",idle,"spread",gap,"moves",moves,flush=True)
