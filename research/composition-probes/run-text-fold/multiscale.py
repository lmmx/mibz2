"""I. A large-window certificate can jump across smaller-support paths."""
from bisect import bisect_right
from itertools import product
from overlap import system, strips
from fold import runs,plain

def gaps(r,n,key):
    at=0
    for lo,hi in sorted((a+(d if key else 0),b+(d if key else 0)) for a,b,d,_ in r)+[(n,n)]:
        if at<lo:
            yield at,lo
        at=hi


def equations(R,p,B,T,jumping=True):
    assert 1<T<=B
    n=sum(w for c,w in R)
    coarse=system(R,p,B)
    if not coarse:
        return None
    families,suffix=coarse
    all_runs=sorted(strips(R))
    thick=[z for z in all_runs if z[1]-z[0]>=T]
    field=sorted(thick+[(a,b,0,None) for a,b in gaps(thick,n,0)])
    starts=[x[0] for x in field]
    def interval(x):
        return field[bisect_right(starts,x)-1]
    def annotate(z):
        s,t,w,spell=z
        x=s
        right=n
        for c in spell:
            _,h,d,v=interval(x)
            assert v[0]==c
            right=min(right,h-x)
            x+=d
        assert x==t and (not spell or right>=w+B-1)
        return s,t,w,spell,right+s
    words=list(map(annotate,families))
    def path(lo,width,mark=False):
        x=lo
        text=b''
        clipped=width
        jumps=steps=0
        while True:
            if jumping:
                entries=[v for v in words if v[0]<=x<v[0]+v[2]+B-1]
                if entries:
                    a,b,u,s,right=max(entries,key=lambda z:len(z[3]))
                    clipped=min(clipped,a+u+B-1-x)
                else:
                    assert not text and mark
                    a,b,u,s,right=annotate(suffix(x,1))
                if s:
                    width=min(width,right-x)
                    x+=b-a
                    text+=s
                    jumps+=1
            a,b,d,s=interval(x)
            width=min(width,b-x)
            if s is None:
                return lo,x,width,text,min(width,clipped),jumps,steps
            x+=d
            text+=s
            steps+=1
            assert len(text)<=n
    total=0
    results=[]
    for a,h in gaps(thick,n,1):
        while a<h:
            z=path(a,h-a)
            total+=z[2]*len(z[3])
            results.append(z)
            a+=z[2]
    if total!=sum(hi-lo for lo,hi,d,c in thick):
        return None
    return [z for z in all_runs if z[1]-z[0]<T],results,path(p,1,True)

def inverse(R,p,B,T):
    data=equations(R,p,B,T)
    if data is None:
        return plain(b''.join(bytes([c])*w for c,w in R),p)
    base=equations(R,p,B,T,False)
    thin,each,seed=data
    assert [z[:4] for z in each]==[z[:4] for z in base[1]]
    assert seed[:4]==base[2][:4]
    n=sum(w for c,w in R)
    _,q,_,text,*_=seed
    while len(text)<n:
        a,b,d,c=next(z for z in thin if z[0]<=q<z[1])
        text+=c
        q+=d
        a,b,w,s,*_=next(z for z in each if z[0]<=q<z[0]+z[2])
        text+=s
        q+=b-a
    return text[:n]

if __name__=='__main__':
    for L,p,B,T in [(b'nnbaaa',3,2,2),(b'baaaaaaaaa',0,3,2),(b'babaaaa',0,4,2),(b'aba',1,4,3),(b'aaaa',0,4,2)]:
        print(L,p,B,T,equations(runs(L),p,B,T),inverse(runs(L),p,B,T))
    cases=0
    for q,m in [(2,9),(3,7)]:
        for n in range(1,m+1):
            for seq in product(range(q),repeat=n):
                L=bytes(seq)
                for p in range(n):
                    ref=plain(L,p)
                    for b,t in [(2,2),(4,2),(4,3)]:
                        assert inverse(runs(L),p,b,t)==ref
                        cases+=1
    print(cases,'multiscale comparisons')
