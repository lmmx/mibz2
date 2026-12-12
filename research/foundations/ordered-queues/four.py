"""A four-letter primitive ordered-queue lower bound. Use independent cyclic sorting to check the recoding."""
import itertools as it
import random
from collections import Counter
from queue_lower import column, tour, pairs, partners, other, active

def rotations(w):
    # Cyclic prefix doubling with arbitrary ties until words separate.
    n=len(w);k=1;rank=w;order=list(range(n))
    while k<n:
        key=[(a,rank[(i+k)%n]) for i,a in enumerate(rank)]
        order.sort(key=key.__getitem__)
        ranks=[0]*n
        for i,j in zip(order,order[1:]): ranks[j]=ranks[i]+(key[i]!=key[j])
        if ranks[order[-1]]==n-1:return order,ranks
        k*=2;rank=ranks
    raise ValueError('nonprimitive')

def code(i):
    assert 0<=i<81
    return [0,0]+[v for d in [27,9,3,1] for v in [1+((i//d)%3),0]]

def recode(tapes,special=None):
    m=len(tapes[0])
    l,start,size=column(tapes,special)
    n=len(l);p=sorted(range(n),key=l.__getitem__);f=bytes(map(l.__getitem__,p))
    # Each connector v targets a single contiguous range of F-c rows,
    # and those rows have successors in a single ordering class.
    ranges=[set() for _ in range(size)]
    for i in range(start,n):
        b=p[i]
        ranges[f[i]].add((f[b],f[p[b]] in active))
    assert all(len(a)<=1 for a in ranges)
    # Old cycle read in its original orientation.
    first_aux=6*m+sum(l.count(c) for c in active)
    w=[];starts=[];a=6*m
    while True:
        assert f[a] in active
        w.append(f[a]-2);a=p[a]
        if f[a] not in active:
            assert (a<6*m or first_aux<=a<start)
            starts.append((a,len(w)))
            w.extend(code(f[p[a]]-21))
            a=p[p[a]]
        if a==6*m:break
        assert len(w)<=n*10
    assert len(starts)==18*m+18
    assert len(w)==204*m+216
    order,rank=rotations(w)
    # Every passive shuffle is a prefix in the same order as before.
    assert [rank[pos] for _,pos in sorted(starts)]==list(range(len(starts)))
    L=bytes(w[i-1] for i in order)
    return L,6*m,w,rank

def check(tapes,special=None):
    m=len(tapes[0])
    l,primary,w,rank=recode(tapes,special)
    n=len(l);p=sorted(range(n),key=l.__getitem__);f=bytes(map(l.__getitem__,p))
    i=rank.index(primary)
    u=primary;hits=[];text=[];path=[]
    for t in range(n):
        assert u==rank[(i+t)%n] and f[u]==w[(i+t)%n]
        if u<6*m:hits.append(u)
        path.append(u);text.append(f[u])
        u=p[u]
    assert u==primary
    ring=text+text[:3]
    starts=[j for j in range(n) if len(set(ring[j:j+4]))==1]
    if special is None: assert not starts
    else:
        s,h,j=special
        assert len(starts)==1
        i=starts[0];assert i+4<n and text[i]==1+s
        z=pairs.index(partners(s)[h])
        index=j if h==0 else j-2
        assert index>=0
        want=z*2*m+2*index+(tapes[z][index]^(s==pairs[z][1]))
        assert path[i+4]==want,(special,path[i+4],want)
        assert text[i+4]==0
    assert len(hits)==6*m
    for u,v in zip(hits,hits[1:]+hits[:1]):
        z,j=divmod(u,2*m)
        if j==0:z=(z-1)%3
        dest=z*2*m+2*(j%m)+(tapes[z][j%m]^(j//m))
        assert dest==v,(u,v,dest)
    return l

def audit():
    rng=random.Random(37541)
    for m,trials in [(8,10),(16,10),(32,3),(64,2),(128,2),(512,1)]:
        tests=0;template={}
        for _ in range(trials):
            tapes=[tour(m,rng) for _ in pairs]
            base=check(tapes);tests+=1
            assert template.setdefault(None,base[6*m:])==base[6*m:]
            assert base[:6*m]==bytes(1+(a,b)[x^d] for (a,b),t in zip(pairs,tapes) for x in t for d in range(2))
            for s,h in it.product(range(3),range(2)):
                lo=0 if h==0 else 2
                for j in (range(lo,m-3) if m<=32 else (lo,m//2,m-4)):
                    key=s,h,j;l=check(tapes,key);tests+=1
                    assert template.setdefault(key,l[6*m:])==l[6*m:]
                    assert Counter(l)==Counter(base)
                    assert l[:6*m]==base[:6*m]
                    assert all(c==d or {c,d}=={1+s,1+other(s,h)} for c,d in zip(base,l))
        print(m,len(base),6*m,len(set(base)),tests,flush=True)
if __name__=='__main__':audit()
