"""Independently test tail-residual and no-op law and dual orientations."""
from collections import Counter
from itertools import permutations,product
from bridge_audit import inputs
from gaps import encode
import json, sys

def run(A,B,W,n,ret,atoms,count,literal=False,reverse=False):
    x,y,h,J,S,T=encode(A,B,len(A))
    J[h]=y
    J[0]=0
    W=W.copy()
    length=[0]*len(W)
    for i in atoms:length[i]=1
    if literal:
        A=A.copy()
        B=B.copy()
        widths=W.copy()
        words={i:((i,) if length[i] else ()) for i in A}
        spells=words.copy()
    last="I"
    side=False
    only=False
    k=0
    c=Counter()
    empty=[]
    wx,wy=W[x],W[y]
    while n:
        if literal:
            assert x==A[-1] and y==B[-1] and wx==widths[x] and wy==widths[y]
            assert all(((i==x or i==y) or W[i]==widths[i]) and spells[i]==words[i] for i in A)
        u=wx<wy
        f=x if u else y
        r=y if u else x
        tie=wx==wy
        e="A" if u else "T" if tie else "B"
        step=min(wx,wy)
        assert n>=step>0
        n-=step
        c["steps"]+=1
        if not tie:
            if u!=only:c["flex"]+=1
            only=u
        if h and u!=side:
            J[h]=f
            c["switch"]+=1
        elif h:
            assert J[h]==f
        wrote=h and u!=side
        if W[f]!=(wx if u else wy):
            assert (last=="A" and not u) or (last=="B" and u)
            W[f]=wx if u else wy
            c["stored"]+=1
            wrote=True
        if x!=y and length[r]:
            c["payload"]+=1
            if length[f]:c["join"]+=1
            length[f]+=length[r]
            wrote=True
            if literal:spells[f]=spells[x]+spells[y]
        c["winner-empty-"+e]+=not length[r]
        c["strict"]+=not tie
        if not wrote and not tie:
            k+=1
            c["pure-"+e]+=1
            c["pure"]+=1
        elif k:
            empty.append(k)
            k=0
        if literal:
            if x!=y:words[f]=words[x]+words[y]
            if tie:
                A.pop()
                B.pop()
                if x!=y:B[B.index(x)]=y
            else:
                row=A if u else B
                row.pop()
                row.insert(row.index(r)+1,f)
                widths[r]-=step
        if u:
            wy-=wx
            h=x
            x=J[x]
            wx=W[x]
        else:
            v=T[y]
            q=J[v]
            h=v
            if not tie:
                wx-=wy
            else:
                p=J[x]
                a=S[x]
                S[v]=a
                T[a]=v
                if x!=y:
                    b=T[x]
                    S[b]=y
                    T[y]=b
                if v==x:h=0
                x=p
                wx=W[x]
            y=q
            wy=W[y]
        side=u
        last=e
    if k:empty.append(k)
    for i,w in ((x,wx),(y,wy)):
        if i and W[i]!=w:
            c["stored"]+=1
            W[i]=w
    for k in empty:c["length-"+str(k)]+=1
    v=y
    result=[]
    while v:
        result.append((W[v],length[v]))
        g=T[v]
        v=x if h==g else J[g]
    if literal:assert result==[(widths[i],len(words[i])) for i in B[::-1]]
    assert sum(w for w,m in result)==ret
    v=x
    image=[]
    while v:
        image.append((W[v],length[v]))
        v=y if h==v else J[v]
    if literal:assert image==[(widths[i],len(words[i])) for i in A[::-1]]
    count.update(c)
    return (result,image) if reverse else (image,result)

def case(a,b,w,n,r,s,lit=False):
    assert run(a,b,w,n,r,s,counts[0],lit)==run(b,a,w,n,r,s,counts[1],lit,True)

counts=[Counter(),Counter()]
if len(sys.argv)==1:
    for n in range(1,7):
        for b in permutations(range(1,n+1)):
            for w in product(range(1,4 if n<=5 else 3),repeat=n):
                case(list(range(1,n+1)),list(b),[0]+list(w),sum(w),0,list(b[::2]),True)
else:
    for t in inputs(sys.argv[1]):case(*t)
for c in counts:
    print({k:v for k,v in c.items() if not k.startswith("length-")})
    print(sorted((int(k[7:]),v) for k,v in c.items() if k.startswith("length-")))

