"""Exchange two jobs in the same small window. Capacities are known in advance."""
from tolls import read

def schedule(a,width):
    w=[x["work"] for x in a]*4
    lanes=[[] for _ in range(10)]
    loads=[0]*10
    rounds=0
    for lo in range(0,len(w),width):
        at=[[] for _ in range(10)]
        for j in sorted(range(lo,min(lo+width,len(w))),key=lambda j:-w[j]):
            k=loads.index(min(loads));loads[k]+=w[j];at[k].append(j)
        while max(loads)-min(loads)>8:
            # Minimize sum of squared loads by transfers or swaps.
            best=0
            for l in range(10):
                for r in range(10):
                    diff=loads[l]-loads[r]
                    if diff<=0:continue
                    for i in at[l]:
                        for j in [None]+at[r]:
                            d=w[i] if j is None else w[i]-w[j]
                            gain=d*(diff-d)
                            if gain>best:
                                best=gain;move=l,r,i,j,d
            if not best:break
            l,r,i,j,d=move;loads[l]-=d;loads[r]+=d
            at[l].remove(i);at[r].append(i)
            if j is not None:at[r].remove(j);at[l].append(j)
            rounds+=1
        for to,g in zip(lanes,at):to.extend(sorted(g))
    # Regenerate all independent start and end times.
    s=[0]*len(w);e=[0]*len(w);ass=[-1]*len(w)
    for k,js in enumerate(lanes):
        t=0
        for j in js:
            assert ass[j]==-1
            ass[j]=k;s[j]=t;t+=w[j];e[j]=t
        assert t==loads[k]
    assert min(ass)>=0 and sum(loads)==sum(w)
    from bisect import bisect_left
    last=0;starts=sorted(s);live=0
    for i,t in enumerate(e):
        last=max(last,t)
        live=max(live,bisect_left(starts,last)-i)
    print(width,rounds,max(loads),max(loads)/4905000,411431400-max(loads),live)
    return ass,s,e

if __name__=="__main__":
    for v in ["carrier","room"]:
        print(v,"width moves peak ms margin max_live")
        a=read(v)
        for width in [10,20,40,80,160,320]:
            ass,s,e=schedule(a,width)
            if width==160:
                with open("dispatch_"+v+".tsv","w") as out:
                    print("job","worker","start","end",sep="\t",file=out)
                    for j,k in enumerate(ass):print(j,k,s[j],e[j],sep="\t",file=out)
