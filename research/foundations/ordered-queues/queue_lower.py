"""Proof companion. All columns are built directly as last columns. No text oracle is used in construction."""
import itertools as it
import random
from collections import Counter
pairs=[(0,1),(0,2),(1,2)]
active=[3,4,5]

def partners(s):
    return [p for p in pairs if s in p]

def other(s,h):
    return 3-sum(partners(s)[h])

def tour(m,rng):
    # Initial binary de Bruijn successor choices, join cycles with available switches.
    v=[rng.randrange(2) for _ in range(m)]
    parent=list(range(2*m))
    def root(i):
        while parent[i]!=i:
            parent[i]=parent[parent[i]]
            i=parent[i]
        return i
    def join(i,j):
        i,j=root(i),root(j)
        if i==j:return False
        parent[i]=j
        return True
    for j,x in enumerate(v):
        join(j,2*j+x);join(m+j,2*j+1-x)
    order=list(range(m));rng.shuffle(order)
    for j in order:
        if join(j,m+j):v[j]^=1
    assert len({root(i) for i in range(2*m)})==1
    p=0
    for i in range(2*m):
        p=2*(p%m)+(v[p%m]^(p//m))
        assert (p==0)==(i==2*m-1)
    return v

def extract(m,j,x,y):
    # First m return to Y, last m give exits. j=m-1 realizes the identity.
    z=m-j-1
    return [x]+[y]*z+[x]*j+[y]*j+[x]*z+[y]

def column(tapes,special=None):
    # special=(s, h, j) with j relative to a variable group in D, not a tape index.
    m=len(tapes[0]);k=m-3
    assert m>=8 and all(len(v)==m for v in tapes)
    if special is not None:
        assert special[0] in range(3) and special[1] in range(2) and 0<=special[2]<k
    # rows[z] = L restricted to F_z in bucket order. 0..2 are tape buckets.
    rows=[]
    for (a,b),v in zip(pairs,tapes):
        rows.append([active[(a,b)[bit^r]] for bit in v for r in range(2)])
    # 2m to tape buckets, 2m to each pair of other boxes together, 6 local self,
    # 4m into extraction, variable incidence into the nine transpositions.
    for s in range(3):
        x,y=[active[other(s,h)] for h in range(2)]
        c=active[s];p=[None]*(8*m+9+3*sum(other(i,1)==s for i in range(3)))
        p[:2*m]=[x]*k+[c]+[y]*k+[c]*5
        q=2*m+s*m
        p[q:q+6]=[x,y,y,y,x,x]
        if special and special[0]==s:
            _,h,j=special
            if h==0:
                p[j]=c;p[k]=p[2*m-2]=p[2*m-1]=x
                p[q:q+6]=[c,y,y,y,c,x]
            else:
                p[k+1+j]=c
                for i in [0,2,3,4]:p[2*m-5+i]=y
                p[q:q+6]=[x,c,c,c,x,x]
        rows.append(p)
    extractors={};switch={}
    for s in range(3):
        for h in range(2):
            x,y=active[s],active[other(s,h)]
            j=special[2] if special and special[:2]==(s,h) else m-1
            extractors[s,h]=len(rows)
            rows.append(extract(m,j,x,y))
        x,y=active[s],active[other(s,1)]
        for i in range(3):
            switch[s,i]=len(rows)
            rows.append([y,x] if special and special[:2]==(s,1) else [x,y])
    # inport[z,c] = first occurrence coordinate in F_c of a c from bucket z.
    curs=Counter();inport={}
    for z,p in enumerate(rows):
        for c in active:inport[z,c]=curs[c]
        curs.update(p)
    assert all(curs[c]==len(rows[c]) for c in active)
    # Each vertex of each passive shuffle has one destination in an active bucket.
    # Store that as a name pair, then realize constant stretches by relay buckets.
    wiring={}
    def send(src,z,c,i):
        assert src not in wiring and i>=0
        wiring[src]=(c,inport[z,c]+i)
    for s in range(3):
        x=active[s]
        names=[None]*(2*m)
        for h in range(2):
            z=pairs.index(partners(s)[h])
            for j in range(m):
                u=j+(m if pairs[z][1]==s else 0)
                # Three independent cycles splice by cycling outgoing ports of row 0.
                names[h*m+j]=((z+1)%3 if u==0 else z,u)
        # D sinks in the idle order. D = group0 a group1 b1 ... b5.
        sinks=names[:k]+[names[k],names[-2],names[-1]]+names[k+1:k+1+k]+names[-5:-2]
        assert len(sinks)==2*m
        wires=[]
        for h in range(2):
            z=extractors[s,h]
            for j in range(m):
                send(sinks[h*m+j],z,x,j)
                send((z,j),z,active[other(s,h)],j)
                wires.append((z,m+j))
        # Correct the four tail ports after extracting in the second group.
        for i,(l,r) in enumerate([(m-2,2*m-3),(m-1,2*m-1),(2*m-3,2*m-2)]):
            z=switch[s,i]
            send(wires[l],z,x,0);send(wires[r],z,active[other(s,1)],0)
            wires[l]=(z,0);wires[r]=(z,1)
        for h in range(2):
            for i in range(m):send(wires[h*m+i],x,active[other(s,h)],i)
    base=len(rows)
    for z in range(base):
        if z in active:continue
        i=0
        while i<len(rows[z]):
            c,u=wiring[z,i];j=i+1
            while j<len(rows[z]) and wiring[z,j]==(c,u+j-i):j+=1
            assert rows[c][u:u+j-i]==[None]*(j-i)
            rows[c][u:u+j-i]=[len(rows)]*(j-i)
            rows.append([z]*(j-i));i=j
    assert len(rows)<=256 and sum(map(len,rows))==60*m+72
    return bytes(it.chain.from_iterable(rows)),sum(map(len,rows[:base])),len(rows)

def check(tapes,special=None):
    m=len(tapes[0])
    l,primary,alpha=column(tapes,special)
    n=len(l);p=sorted(range(n),key=l.__getitem__)
    f=bytes(map(l.__getitem__,p))
    # trace the entire marked cycle and identify cyclic quartets
    path=[];u=primary
    for i in range(n):
        path.append(u);u=p[u]
        assert (u==primary)==(i==n-1)
    text=bytes(f[j] for j in path)
    ring=text+text[:3]
    squares=[i for i in range(n) if ring[i]==ring[i+1]==ring[i+2]==ring[i+3]]
    if special is None:assert not squares
    else:
        s,h,j=special
        assert len(squares)==1
        i=squares[0];assert i+4<n and text[i]==active[s]
        z=pairs.index(partners(s)[h])
        index=j if h==0 else j-2
        assert index>=0
        want=z*2*m+2*index+(tapes[z][index]^(s==pairs[z][1]))
        assert path[i+4]==want,(special,path[i+4],want)
    hits=[j for j in path if j<6*m]
    assert len(hits)==6*m
    for u,v in zip(hits,hits[1:]+hits[:1]):
        z,j=divmod(u,2*m)
        if j==0:z=(z-1)%3
        dest=z*2*m+2*(j%m)+(tapes[z][j%m]^(j//m))
        assert dest==v,(u,v,dest)
    return l,primary,alpha

def audit():
    rng=random.Random(37541)
    for m,trials in [(8,10),(16,10),(32,3),(64,2),(128,2),(512,1)]:
        tests=0
        for _ in range(trials):
            tapes=[tour(m,rng) for _ in pairs]
            base,p,a=check(tapes);tests+=1
            for s,h in it.product(range(3),range(2)):
                lo=0 if h==0 else 2
                for j in (range(lo,m-3) if m<=32 else (lo,m//2,m-4)):
                    l,q,b=check(tapes,(s,h,j));tests+=1
                    assert (p,a,Counter(base))==(q,b,Counter(l))
                    assert l[:6*m]==base[:6*m]
                    assert all(c==d or {c,d}=={active[s],active[other(s,h)]} for c,d in zip(base,l))
        print(m,len(base),p,a,tests)
if __name__=='__main__':audit()
