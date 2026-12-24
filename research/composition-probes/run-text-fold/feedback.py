"""Acyclic evaluation of run queues. Only a chronological cut edge gets a new port."""
from bisect import bisect_right
from collections import deque
from itertools import product
from fold import plain, runs


def network(R, p, rev=False):
    n=sum(w for c,w in R)
    if not 0<=p<n:
        raise ValueError('origPtr')
    hist=[0]*257
    for c,w in R:
        hist[c+1]+=w
    for i in range(256):
        hist[i+1]+=hist[i]
    internal=[]
    labels=[]
    s=0
    for c,w in R:
        t=hist[c]
        hist[c]+=w
        a,b=(t,s) if rev else (s,t)
        (internal if w>1 else labels).append((a,b,w,c))
        s+=w
    k=len(internal)
    labels.sort()
    order=sorted(range(len(labels)),key=lambda i:labels[i][1])
    terms=[None]*len(labels)
    mark=None
    for i,j in enumerate(order):
        x,y,w,c=labels[j]
        terms[j]=(c,i)
        if x==p:
            mark=(i,-1)

    def partition(side):
        last=serial=0
        for q,w,j in sorted([(v[side],v[2],i) for i,v in enumerate(internal)]+[(n,0,k)]):
            if last<q:
                yield last,q,k+serial
                serial+=q-last
            if w:
                yield q,q+w,j
            last=q+w
    src=list(partition(1))
    dst=list(partition(0))
    i=j=0
    edges=[]
    ins=[[] for _ in internal]
    outs=[[] for _ in internal]
    while i<len(src):
        x,a,u=src[i]
        y,b,v=dst[j]
        q=max(x,y)
        z=min(a,b)
        if u<k:
            outs[u].append(len(edges))
        else:
            u+=q-x
        if v<k:
            ins[v].append(len(edges))
        else:
            v+=q-y
        edges.append((u,v,z-q))
        i+=a==z
        j+=b==z
    return internal,terms,mark,edges,ins,outs


def construct(R,p,rev=False,descending=False,verbose=False):
    nodes,terms,mark,edges,ins,outs=network(R,p,rev)
    k=len(nodes)
    # Any vertex order works. Choose sources first, then the lightest unsatisfied queue.
    incoming=[sum(edges[e][2] for e in adj if edges[e][0]<k) for adj in ins]
    available=set(range(k))
    schedule=[]
    while available:
        i=min(available,key=lambda a:(incoming[a],-a if descending else a))
        available.remove(i)
        schedule.append(i)
        for e in outs[i]:
            _,j,w=edges[e]
            if j<k:
                incoming[j]-=w
    time=[None]*k
    for t,i in enumerate(schedule):
        time[i]=t
    routes=[None]*len(edges)
    ends=[None]*len(edges)
    eqs=[]
    for e,(u,v,w) in enumerate(edges):
        if u>=k:
            routes[e]=[(u-k,w,b'')]
        if v>=k:
            ends[e]=v-k
        if u<k and v<k and time[u]>=time[v]:
            # An identity translation between whole ordered ranges.
            a=len(terms)
            ends[e]=a
            routes[e]=[(a,w,b'')]
            terms.extend((None,a+i) for i in range(w))
    if verbose:
        print('graph',nodes,edges,'order',schedule,'ports',terms)
    def send(e,parts):
        if ends[e] is None:
            routes[e]=parts
        else:
            d=ends[e]
            for s,w,word in parts:
                eqs.append((s,d,w,word))
                d+=w
    for e,(u,v,w) in enumerate(edges):
        if u>=k and v>=k:
            send(e,routes[e])
    for i in schedule:
        x,y,w,c=nodes[i]
        queue=deque()
        for e in ins[i]:
            for s,h,word in routes[e]:
                if x<=p<x+h:
                    mark=(s+p-x,len(word))
                queue.append((s,h,word+bytes([c])))
                x+=h
        for e in outs[i]:
            required=edges[e][2]
            parts=[]
            while required:
                s,h,word=queue.popleft()
                used=min(h,required)
                parts.append((s,used,word))
                if used<h:
                    queue.appendleft((s+used,h-used,word))
                required-=used
            send(e,parts)
        assert not queue
    eqs.sort()
    assert mark is not None
    return terms,eqs,mark


def invert(R,p,rev=False,descending=False,verbose=False):
    terms,eqs,(start,off)=construct(R,p,rev,descending,verbose)
    if verbose:
        print('equations',eqs,'mark',(start,off))
    n=sum(w for c,w in R)
    assert sum(w*len(x) for s,t,w,x in eqs)+sum(c is not None for c,_ in terms)==n
    base=[s for s,t,w,x in eqs]
    row=start
    cycle=bytearray()
    for _ in range(len(terms)):
        s,t,w,word=eqs[bisect_right(base,row)-1]
        assert s<=row<s+w
        cycle+=word
        c,row=terms[t+row-s]
        if c is not None:
            cycle.append(c)
        if row==start:
            break
    assert row==start and cycle
    cycle=cycle[off:]+cycle[:off]
    if not rev:
        cycle.reverse()
    return bytes((cycle*((n+len(cycle)-1)//len(cycle)))[:n])


if __name__=='__main__':
    for L,p in [(b'nnbaaa',3),(b'baaaaaa',0),(b'aba',1),(b'ccaaaabbab',3),(b'aaaa',2)]:
        print('L',L,p)
        print('forward',invert(runs(L),p,verbose=True))
    checked=0
    for q,m in [(2,9),(3,7)]:
        for n in range(1,m+1):
            for seq in product(range(q),repeat=n):
                L=bytes(seq)
                for p in range(n):
                    control=plain(L,p)
                    for rev,decreasing in product([False,True],repeat=2):
                        got=invert(runs(L),p,rev,decreasing)
                        assert got==control,(L,p,rev,decreasing,got,control)
                        checked+=1
    print(checked,'small comparisons')
