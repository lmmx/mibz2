"""Two names of an interval gap. Verify all intermediate stops and releases."""
import sys
from itertools import product, permutations
from collections import Counter
from bridge_audit import inputs
from gaps import encode

counts=Counter()

def check(A,B,W,n,ret,small):
    k=len(A)
    x,y,h,J,S,T=encode(A,B,k)
    J[h]=y
    J[0]=0
    R=T.copy()
    mate=list(range(k+1))
    K=J.copy()
    if small:
        words={i:(i,) for i in A}
        spelling=words.copy()
    prev=False
    c=Counter()

    def release():
        if small:
            sx,sy,sh,j,ss,tt=encode(A,B,k)
            assert (sx,sy,sh)==(x,y,h)
            assert set(mate[R[i]] for i in B)==set(A)
            for i in B:
                g=mate[R[i]]
                assert g==tt[i] and mate[g]==R[i]
                assert K[R[i]]==K[g] and (g==h or K[g]==j[g])
                assert words[i]==spelling[i]
                assert g==R[i] or R[i] not in A
        links={}
        loc={}
        z=y
        nxt=h
        pos=sum(W[t] for t in A) if small else ret
        while z:
            r=R[z]
            g=mate[r]
            assert T[z]==g and J[g]==K[r] and g not in (None,0)
            if r!=g:c["release-alias"]+=1
            assert z not in loc
            pos-=W[z]
            assert pos>=0
            loc[z]=pos
            links[z]=nxt
            z,nxt=(x,0) if g==h else (K[r],g)
        assert pos==0
        seen=[]
        while nxt:
            seen.append(nxt)
            assert len(seen)<=len(links)
            nxt=links[nxt]
        assert len(seen)==len(links)
        if small:
            assert seen==A
            for i in B:
                assert loc[i]==pos
                pos+=W[i]
    if small:release()
    while n:
        a,b=W[x],W[y]
        assert 0<min(a,b)<=n
        n-=min(a,b)
        take=a<b
        z=x if take else y
        c["steps"]+=1
        if h and prev!=take:
            c["patch"]+=1
            c["patch-alias"]+=mate[h]!=h
            K[h]=z
            K[mate[h]]=z
        elif h:assert K[h]==K[mate[h]]==z
        prev=take
        J[h]=z
        if small:
            if x!=y:
                words[z]=words[A[-1]]+words[B[-1]]
                spelling[z]=spelling[x]+spelling[y]
            if take:
                A.pop()
                A.insert(A.index(y)+1,x)
            elif a>b:
                B.pop()
                B.insert(B.index(x)+1,y)
            else:
                A.pop()
                B.pop()
                if x!=y:B[B.index(x)]=y
        if take:
            assert K[x]==J[x]
            W[y]-=a
            h,x=x,K[x]
        else:
            r=R[y]
            v,q=mate[r],K[r]
            assert v==T[y] and q==J[v]
            if a>b:
                c["B-alias"]+=r!=v
                W[x]-=b
                h,y=v,q
            else:
                c["T-alias"]+=r!=v
                d,p=mate[x],K[x]
                assert p==J[x]
                if v!=x:
                    assert r!=d and d!=v and x!=r
                    c["retarget" if d!=x else "create"]+=1
                    mate[v]=d
                    mate[d]=v
                    K[v]=K[d]=q
                if x!=y:R[y]=R[x]
                a0=S[x]
                S[v]=a0
                T[a0]=v
                if x!=y:
                    b0=T[x]
                    S[b0]=y
                    T[y]=b0
                h,x,y=(0 if v==x else v),p,q
        if small:release()
    if not small:release()
    counts.update(c)

if len(sys.argv)==1:
    for n in range(1,7):
        for b in permutations(range(1,n+1)):
            for w in product(range(1,4 if n<=5 else 3),repeat=n):
                check(list(range(1,n+1)),list(b),[0]+list(w),sum(w),0,True)
else:
    for a,b,w,n,r,s in inputs(sys.argv[1]):check(a,b,w,n,r,False)
print(dict(sorted(counts.items())))

