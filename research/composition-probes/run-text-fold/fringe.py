"""M. One increasing origin cursor. No masks or per-origin visits."""
from bisect import bisect_right
from itertools import product
from halo import strips
from fold import runs,plain

def field(R,T,lf):
    n=sum(w for c,w in R)
    raw=list(strips(R))
    if lf:raw=[(a+d,b+d,-d,w) for a,b,d,w in raw]
    v=[]
    missing=[]
    m=0
    for a,b,d,c in sorted(raw):
        if b-a>=T:
            v.append((a,b,d,c))
        else:
            if v and not v[-1][-1]:
                x,_,y,_=v.pop()
                v.append((x,b,y,b''))
            else:
                v.append((a,b,m-a,b''))
            missing.append((a+d,b+d,m,c))
            m+=b-a
    origins=[]
    pi=[]
    j=0
    for a,b,i,c in sorted(missing):
        pi.append((i,i+b-a,j,c))
        if origins and origins[-1][1]==a:
            origins[-1]=(origins[-1][0],b)
        else:
            origins.append((a,b))
        j+=b-a
    pi.sort()
    return n,v,origins,pi,m

def build(R,p,T,lf=False,sharp=False,diagnose=False):
    n,v,g,pi,m=field(R,T,lf)
    if not 0<=p<n:raise ValueError('origPtr')
    if not m:return None
    starts=[z[0] for z in v]
    opens=[a for a,b in g]
    def direct(x):
        s=b''
        while True:
            a,b,d,w=v[bisect_right(starts,x)-1]
            if not w:return x+d,s
            s+=w;x+=d
    # [x,r) is the current subtree. Some or most of it may be absent.
    j=0
    x=g[0][0]
    r=g[-1][1]
    d=0
    prefix=b''
    stack=[]
    leaves=[]
    visits=push=hits=0
    out=mass=0
    while j<len(g):
        a,b,q,w=v[bisect_right(starts,x+d)-1]
        visits+=1
        e=b-d
        if e<r:
            stack.append((r,d,prefix))
            push+=1
            r=e
            if sharp:
                t=bisect_right(opens,r-1)-1
                r=min(r,g[t][1])
        if w:
            d+=q
            prefix+=w
            continue
        first=len(leaves)
        while x<r:
            stop=min(r,g[j][1])
            width=stop-x
            if diagnose:
                for u in range(x,stop):
                    assert direct(u)==(u+d+q,prefix)
            leaves.append((out,out+width,x+d+q,prefix))
            mass+=width*len(prefix)
            out+=width
            if stop==g[j][1]:
                j+=1
                x=g[j][0] if j<len(g) else n
            else:x=stop
        assert first<len(leaves)
        while stack:
            r,d,prefix=stack.pop()
            if x<r:
                hits+=1
                break
        else:assert x==n
    assert out==m and mass+m<=n
    if sharp:assert hits==push
    if mass+m!=n:return None
    # Locate only the suffix through p. This is bounded by the longest leaf
    # and is charged. Unreachable inner cycles were excluded by the mass check.
    end,seed=direct(p)
    return n,leaves,pi,end,seed,(visits,push,hits)

def decode(R,p,T,lf=False,sharp=False,diag=False):
    z=build(R,p,T,lf,sharp,diag)
    if z is None:
        return plain(bytes(c for c,w in R for _ in range(w)),p)
    n,book,pi,end,seed,_=z
    starts=[a for a,b,t,w in book]
    ranks=[a for a,b,t,w in pi]
    x=end
    text=bytearray()
    while True:
        a,b,t,c=pi[bisect_right(ranks,x)-1]
        assert a<=x<b
        y=x-a+t
        lo,hi,d,w=book[bisect_right(starts,y)-1]
        assert lo<=y<hi
        text+=c+w
        x=y-lo+d
        if x==end:break
    assert text.endswith(seed)
    cycle=seed+text[:len(text)-len(seed)]
    if lf:cycle=cycle[::-1]
    return bytes((cycle*((n+len(cycle)-1)//len(cycle)))[:n])

if __name__=='__main__':
    for L,p in [(b'nnbaaa',3),(b'aba',1),(b'aaaa',0),(b'eefbfdcaa',8),(b'hbcaafaaaa',1)]:
        print(L,p,decode(runs(L),p,2),build(runs(L),p,2))
    count=0
    for q,lim in [(2,9),(3,7)]:
        for n in range(1,lim+1):
            for src in product(range(q),repeat=n):
                L=bytes(c+97 for c in src)
                R=runs(L)
                for p in range(n):
                    ref=plain(L,p)
                    for T in [2,3,4]:
                        for lf in [False,True]:
                            for sharp in [False,True]:
                                assert decode(R,p,T,lf,sharp,p==0)==ref
                                count+=1
    print(count,'fringe comparisons')
