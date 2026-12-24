"""Maximal common-window paths lifted to overlapping words in Psi order."""
from bisect import bisect_right
from itertools import product
from halo import strips,zipped
from fold import plain,runs


def system(R,p,B=2,cap=16):
    n=sum(w for c,w in R)
    if not 0<=p<n:
        raise ValueError('origPtr')
    assert B>0 and cap>0
    layer=[]
    for k in zipped(R,B,cap):
        layer.append(([z[0] for z in k],k))
    # Ranges of valid window origins in image order. Virtual endpoint
    # windows can start below zero or beyond n-B. They have no valid step.
    ranges=sorted((s+d,t+d-B+1) for s,t,d,x in layer[0][1])
    def follow(q,width):
        start=q
        word=b''
        j=len(layer)-1
        while j>=0:
            starts,table=layer[j]
            i=bisect_right(starts,q)-1
            if i>=0 and q+B<=table[i][1]:
                s,e,d,w=table[i]
                width=min(width,e-B+1-q)
                q+=d
                word+=w
                if len(word)>n:
                    return None
                if j==len(layer)-1:
                    continue
            else:
                # If a neighbouring lane can take a bigger jump, its path
                # cannot belong to this equal-itinerary family.
                if i+1<len(starts):
                    width=min(width,starts[i+1]-q)
            j-=1
        assert width>0
        return (start,q,width,word)
    eqs=[]
    q=1-B
    mass=0
    for lo,hi in ranges+[(n,n)]:
        while q<lo:
            z=follow(q,lo-q)
            if z is None:
                return None
            s,t,w,word=z
            mass+=len(word)*w
            eqs.append(z)
            q+=w
        q=hi
    if mass!=sum(v-u for u,v in ranges):
        return None
    return eqs,follow


def invert(R,p,B=2,cap=16,policy='long',chain=False):
    result=system(R,p,B,cap)
    if result is None:
        return plain(b''.join(bytes([c])*w for c,w in R),p),True
    eqs,follow=result
    n=sum(w for c,w in R)
    base=sorted(strips(R))
    starts=[r[0] for r in base]
    q=p
    out=bytearray()
    while len(out)<n:
        fits=[z for z in eqs if z[0]<=q<z[0]+z[2]+(0 if policy=='fixed' else B-1)]
        if fits:
            x,y,u,word=max(fits,key=lambda z:len(z[3])) if policy=='long' else fits[0]
        elif not out:
            x,y,u,word=follow(p,1)
        else:
            assert chain
            x=y=q
            word=b''
        out+=word
        q+=y-x
        if word and chain:
            continue
        if len(out)<n:
            x,e,d,c=base[bisect_right(starts,q)-1]
            assert x<=q<e
            out+=c
            q+=d
    return bytes(out[:n]),False


if __name__=='__main__':
    for L,p,B in [(b'nnbaaa',3,2),(b'abbbbbbbbaaaa',7,3),(b'baaaaaaaaa',0,3),(b'aba',1,2),(b'aaaa',3,2)]:
        v=system(runs(L),p,B)
        print(L,p,B,v and v[0],invert(runs(L),p,B))
    tested=0
    for q,m in [(2,9),(3,7)]:
        for n in range(1,m+1):
            for seq in product(range(q),repeat=n):
                L=bytes(seq)
                for p in range(n):
                    ref=plain(L,p)
                    for B,cap,policy,chain in [(2,1,'fixed',0),(2,4,'long',0),(3,2,'left',0),
                                               (2,2,'long',1),(5,8,'long',0)]:
                        got,_=invert(runs(L),p,B,cap,policy,chain)
                        assert got==ref,(L,p,B,policy,ref,got)
                        tested+=1
    print(tested,'comparisons')
