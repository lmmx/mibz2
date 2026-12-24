"""O. A forest makes the surviving queue's word independent of its rank."""
from bisect import bisect_right
from collections import Counter,defaultdict,deque
from itertools import product
from fold import runs,plain
from halo import strips


def classify(R,k,B):
    n=sum(w for c,w in R)
    assert k>=0 and B>=0
    cells=[0,n]
    # The intersection of C and an L run is one input contact.
    raw=[(s+d,u+d,s,c) for s,u,d,c in strips(R)]
    for level in range(k+1):
        rows=[[] for _ in cells[:-1]]
        a=0
        for l,r,t,c in raw:
            while l<r:
                if l==cells[a+1]:a+=1
                w=min(r,cells[a+1])-l
                rows[a].append((l,t,w,c))
                t+=w;l+=w
        if level==k:return cells,rows
        # Prepend one letter. For each group the first t is its start.
        cuts=set(cells)
        for contacts in rows:
            seen=set()
            for s,t,w,c in contacts:
                if c in seen:continue
                seen.add(c)
                j=bisect_right(cells,t)-1
                if cells[j+1]-cells[j]>B:cuts.add(t)
        if len(cuts)==len(cells):return cells,rows
        cells=sorted(cuts)


def prepare(R,p,k,B,supply=None):
    if supply is not None:
        cells,rows,colours=supply
    else:
        cells,rows=classify(R,k,B)
    if not 0<=p<cells[-1]:raise ValueError('origPtr')
    links={}
    labels={}
    mass={}
    for i,contacts in enumerate(rows):
        freq=Counter()
        for s,t,w,c in contacts:freq[c]+=w
        a=min(freq,key=lambda c:(-freq[c],c)) if supply is None else colours[i]
        u=v=None
        m=0
        for s,t,w,c in contacts:
            if c!=a:continue
            if u is None:u=v=t
            assert t==v
            v+=w;m+=w-int(s<=p<s+w)
        j=bisect_right(cells,u)-1
        assert v<=cells[j+1]
        if m:links[i]=j;mass[i]=m;labels[i]=a
    # Remove a least-live-mass link of each directed cycle, ties by rank.
    done=set()
    for i in range(len(rows)):
        path={}
        while i in links and i not in done and i not in path:
            path[i]=len(path);i=links[i]
        if i in path:
            cut=min(list(path)[path[i]:],key=lambda z:(mass[z],z))
            del links[cut]
        done.update(path)
    degree=Counter(links.values())
    order=[i for i in range(len(rows)) if not degree[i]]
    for i in order:
        if i in links:
            j=links[i];degree[j]-=1
            if not degree[j]:order.append(j)
    assert len(order)==len(rows)
    height={}
    for i in reversed(order):
        height[i]=height[links[i]]+1 if i in links else 0
    return cells,rows,links,labels,order,height


def build(R,p,k,B,show=False,supply=None):
    cells,rows,links,labels,order,height=prepare(R,p,k,B,supply)
    incoming=defaultdict(list)
    terminal=[]
    parts=[]
    maxima=Counter()
    if show:print('cuts',cells,'live',[(i,links[i],labels[i]) for i in links])
    for i in order:
        a,b=cells[i:i+2]
        q=deque()
        x=a
        for l,h,v in sorted(incoming[i]):
            assert l>=x
            if x<l:q.append((x,l-x,i))
            q.extend(v);x=h
        if x<b:q.append((x,b-x,i))
        assert sum(z[1] for z in q)==b-a
        for s,t,w,c in rows[i]:
            while w:
                size=p-s if s<p<s+w else 1 if s==p else w
                live=i in links and c==labels[i] and s!=p
                if not live:terminal.append((t,t+size,s,c))
                keep=[]
                j=s
                while j<s+size:
                    x,h,o=q.popleft()
                    m=min(h,s+size-j)
                    if live:keep.append((x,m,o))
                    else:
                        d=height[o]-height[i]
                        parts.append((j,j+m,x,o,d))
                        maxima[o]=max(maxima[o],d)
                    if m<h:q.appendleft((x+m,h-m,o))
                    j+=m
                if live:incoming[links[i]].append((t,t+size,keep))
                s+=size;t+=size;w-=size
        assert not q
    book={}
    for start,d in maxima.items():
        i=start
        text=bytearray()
        for _ in range(d):
            text.extend(labels[i]);i=links[i]
        book[start]=bytes(text)
    assert sum((b-a)*(d+1) for a,b,_,_,d in parts)==cells[-1]
    if show:print('books',book,'parts',sorted(parts),'terminals',sorted(terminal))
    return cells[-1],sorted(terminal),sorted(parts),book


def decode(R,p,k,B,show=False,supply=None):
    n,terminal,parts,book=build(R,p,k,B,show,supply)
    done=bytearray()
    T=[r[0] for r in terminal]
    P=[r[0] for r in parts]
    q=p
    while len(done)<n:
        a,b,x,o,d=parts[bisect_right(P,q)-1]
        assert a<=q<b
        y=x+(q-a)
        t,u,j,c=terminal[bisect_right(T,y)-1]
        assert t<=y<u
        done+=book[o][:d][::-1]+c
        q=j+y-t
    return bytes(done[:n])


if __name__=='__main__':
    for L,p,k,B in [(b'nnbaaa',3,1,0),(b'hbcaafaaaa',4,3,2),(b'aba',1,4,1),(b'baaaaaa',5,2,3)]:
        print('L',L,p,k,B,decode(runs(L),p,k,B,True))
    total=0
    for q,lim in [(2,9),(3,7)]:
        for n in range(1,lim+1):
            for L in product(range(q),repeat=n):
                L=bytes(L)
                for p in range(n):
                    for k,B in [(1,0),(2,0),(4,2),(7,3)]:
                        assert decode(runs(L),p,k,B)==plain(L,p)
                        total+=1
    print(total,'exact prediction forests')
