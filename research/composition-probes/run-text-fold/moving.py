"""J. Moves on sparse text decisions. The direct graph can be noninjective."""
from bisect import bisect_right
from itertools import product
from multiscale import equations,gaps
from overlap import system,strips
from fold import plain,runs

def moving(R,p,B,T,cut):
    n=sum(w for c,w in R)
    z=system(R,p,B)
    if z is None:return None
    eqs,suffix=z
    field=sorted(strips(R))
    fat=[z for z in field if z[1]-z[0]>=T]
    holes=list(gaps(fat,n,0))
    def lookup(q):
        return next(z for z in field if z[0]<=q<z[1])
    def selected(x):
        return [a for a in eqs if a[0]<=x<a[0]+a[2]+B-1]
    def winner(x):
        a,b,d,w=lookup(x)
        if b-a<T:return None
        fits=selected(x)
        if fits:
            i,j,u,v=max(fits,key=lambda z:len(z[3]))
            if v:
                y=x
                right=n
                for c in v:
                    l,h,m,k=lookup(y)
                    assert k[0]==c
                    right=min(right,x+h-y)
                    y+=m
                return j-i,v,right,i
        if cut is not None and min(x-a,b-1-x)>=B-1:
            return None
        return d,w,b,None
    m=[]
    x=0
    while x<n:
        z=winner(x)
        y=x+1
        while y<n and winner(y)==z and (not cut or y-x<cut):
            y+=1
        if z:m.append((x,y,*z))
        x=y
    ends=[b for a,b,*_ in m]
    hints=[bisect_right(ends,a+d) for a,b,d,*_ in m]
    def trace(x,width):
        q=x
        j=bisect_right(ends,x)
        text=b''
        while j<len(m) and m[j][0]<=x:
            a,b,d,v,right,k=m[j]
            assert x<b
            text+=v
            width=min(width,right-x)
            x+=d
            j=hints[j]
            while j<len(m) and ends[j]<=x:j+=1
            assert len(text)<=n
        a,b=next(z for z in holes if z[0]<=x<z[1])
        return q,x,min(width,b-x),text
    result=[]
    mass=0
    for lo,hi in gaps(fat,n,1):
        while lo<hi:
            z=trace(lo,hi-lo)
            result.append(z)
            mass+=z[2]*len(z[3])
            lo+=z[2]
    if mass!=sum(b-a for a,b,d,w in fat):return None
    if selected(p):mark=trace(p,1)
    else:
        _,x,u,v=suffix(p,1)
        _,y,_,w=trace(x,1)
        mark=(p,y,1,v+w)
    return m,hints,result,mark

def invert(R,p,B,T,cut):
    prog=moving(R,p,B,T,cut)
    if not prog:
        return plain(b''.join(bytes([c])*w for c,w in R),p)
    thin,baseline,mark=equations(R,p,B,T)
    _,_,rays,seed=prog
    assert [u[:4] for u in baseline]==rays and seed==mark[:4]
    _,x,_,out=seed
    n=sum(w for c,w in R)
    while len(out)<n:
        a,b,d,c=next(u for u in thin if u[0]<=x<u[1])
        x+=d
        a,b,w,v=next(u for u in rays if u[0]<=x<u[0]+u[2])
        x+=b-a
        out+=c+v
    return out[:n]
if __name__=='__main__':
    for L,p,b,t,k in [(b'nnbaaa',3,2,2,0),(b'babaaaa',0,4,2,1),(b'baaaaaaaaa',4,3,2,2),(b'aaaa',2,2,2,1)]:
        print(L,p,b,t,k,moving(runs(L),p,b,t,k),invert(runs(L),p,b,t,k))
    count=0
    for q,m in [(2,9),(3,7)]:
        for n in range(1,m+1):
            for seq in product(range(q),repeat=n):
                L=bytes(seq)
                for p in range(n):
                    ref=plain(L,p)
                    for b,t,k in ((2,2,None),(2,2,0),(3,2,1),(4,3,2)):
                        assert invert(runs(L),p,b,t,k)==ref
                        count+=1
    print(count,'sparse move comparisons')
