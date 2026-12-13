"""One-pass ternary reader. During 'read' each queue exposes only an increasing iterator of physical positions."""
from bisect import bisect_right
from itertools import product
from heapq import merge

def read(n,sizes,primary,queues):
    a,b,c=sizes;h=a+b
    d=1
    while d**4<n:d+=1
    nb=(n+d-1)//d
    hist=[0]*nb
    def trace(paths,x,y,lo,hi):
        for path in paths:
            if len(path)<5 and path[-1]==x:
                path.append(y)
                if len(path)==5 and primary not in path[1:]:
                    return y
        if y>x and y<hi and len(paths)<5:
            paths.append([x,y])
    # Middle letter. Compute downward threshold and blocked starts.
    paths=[];t=a;depth=0;back=primary;dist=0;down=None
    for x,y in enumerate(queues[1],a):
        hist[y//d]+=1
        z=trace(paths,x,y,a,h)
        if z is not None:return z
        while depth<3 and y>=t:
            t=x;depth+=1
        if y<x:
            if dist<4 and y==back:
                dist+=1;back=x
                continue
            if depth==3:down=y
    def finish(start,steps,queue,lo,hi):
        # hist is now the exact number of occurrences in each physical bin.
        total=[0]
        for size in hist: total.append(total[-1]+size)
        assert total[-1]==hi-lo
        ask=set(start)
        current=ask.copy()
        for _ in range(steps-1):
            bins={bisect_right(total,x-lo)-1 for x in current}
            current={v for i in bins for v in range(max(lo,i*d),min(hi,(i+1)*d))}
            ask.update(current)
        edges={x:y for x,y in enumerate(queue,lo) if x in ask}
        for x in start:
            for i in range(steps):
                if not lo<=x<hi:break
                x=edges[x]
                if x==primary:break
            else:return x
        raise ValueError('no surviving count')
    if down is not None:
        def complement():
            i=0
            for j in merge(queues[0],queues[2]):
                yield from range(i,j)
                i=j+1
            yield from range(i,n)
        return finish([down],3,complement(),a,h)
    # Compute last-letter histogram by subtraction. Follow all viable first-letter paths.
    paths=[]
    for x,y in enumerate(queues[0]):
        hist[y//d]+=1
        z=trace(paths,x,y,0,a)
        if z is not None:return z
    for i in range(nb):hist[i]=min(d,n-d*i)-hist[i]
    return finish(range(max(h,n-5),n),4,queues[2],h,n)

def check(l,stats,marks=None):
    n=len(l);p=sorted(range(n),key=l.__getitem__)
    u=0;path=[]
    for i in range(n):
        path.append(u);u=p[u]
        if u==0 and i<n-1:return
    f=sorted(l)
    text=[f[i] for i in path]
    starts=[j for j in range(n) if all(text[(j+i)%n]==text[j] for i in (1,2,3))]
    if not 1<=len(starts)<=5:return
    q=[[i for i,a in enumerate(l) if a==c] for c in range(3)]
    for k in (range(n) if marks is None else marks):
        keep=[j for j in starts if (j-k)%n+4<n]
        if len(keep)!=1:continue
        j=keep[0];s=path[j];a=text[j]
        want=path[(j+4)%n]
        got=read(n,list(map(len,q)),path[k],list(map(iter,q)))
        assert want==got,(l,path[k],want,got)
        stats[a,p[s]>s]+=1
        stats['many']+=len(starts)>1

def from_text(w,stats,marks):
    from four import rotations
    order,_=rotations(w)
    check([w[j-1] for j in order],stats,marks)

if __name__=='__main__':
    from collections import Counter
    import random
    stats=Counter()
    for n in range(5,12):
        for l in product(range(3),repeat=n): check(l,stats)
        print(n,sum(v for k,v in stats.items() if k!='many'),stats,flush=True)
    rng=random.Random(9375);large=Counter()
    for n in (100,1000,10000,64000):
        for a in range(3):
            w=[a]*4+[(a+1)%3]
            while len(w)<n-1:w.append((w[-1]+rng.choice([1,2]))%3)
            w.append((a+2)%3)
            from_text(w,large,list(range(16)))
        print(n,large,flush=True)
