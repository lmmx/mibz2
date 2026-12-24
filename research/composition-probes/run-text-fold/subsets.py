"""L. Consecutive origin ranks, scattered current rows, common text."""
from bisect import bisect_right
from itertools import product
from halo import strips
from fold import runs,plain

def dep(m,holes):
    z=0
    while m:
        x=holes&-holes
        assert x
        if m&1:z|=x
        holes^=x
        m>>=1
    return z

def sel(m,k):
    return dep(1<<k,m).bit_length()-1

def form(R,W,T,merge):
    intervals=[]
    missing=[]
    n=sum(w for c,w in R)
    assert 1<T<=W
    a=sorted(strips(R))
    total=0
    i=0
    while i<len(a):
        s,_,d,w=a[i]
        j=i+1
        while merge and j<len(a) and a[j][3]==w and a[j][1]+a[j][2]-(s+d)<=W:
            j+=1
        e=a[j-1][1]
        if e-s>=T:
            bits=0
            if j>i+1:
                for l,r,t,_ in a[i:j]:
                    bits|=((1<<(r-l))-1)<<(l+t-s-d)
            intervals.append((s,e,w,s+d,bits))
        else:
            for l,r,t,_ in a[i:j]:
                missing.append((l+t,r+t,total+l-s,w))
            if intervals and not intervals[-1][2]:
                l,_,_,x,_=intervals.pop()
                intervals.append((l,e,b'',x,0))
            else:
                intervals.append((s,e,b'',total,0))
            total+=e-s
        i=j
    missing.sort()
    return n,intervals,missing,total

def roots(ports,W,skip):
    base=0
    buf=0
    for s,t,_,_ in ports:
        while s<t:
            if buf and (s-base>=W or not skip and base+buf.bit_length()!=s):
                yield base,buf
                buf=0
            if not buf:base=s
            end=min(t,base+W)
            buf|=((1<<(end-s))-1)<<(s-base)
            s=end
    if buf:yield base,buf

def build(R,p,W,T,merge=True,skip=True):
    n,v,ports,m=form(R,W,T,merge)
    if not 0<=p<n:raise ValueError('origPtr')
    starts=[z[0] for z in v]
    made=[]
    mark=None
    trans=0
    probes=0
    orig=0
    table=[]
    for a,b,h,w in ports:
        table.append((h,h+b-a,orig,w))
        orig+=b-a
    table.sort()
    assert orig==m
    orig=0
    for base,buf in roots(ports,W,skip):
        todo=[(orig,base,buf,b'')]
        orig+=buf.bit_count()
        while todo:
            i,x,mask,s=todo.pop()
            if x<=p<x+W and mask>>(p-x)&1:
                assert not mark
                mark=(i+(mask&((1<<(p-x))-1)).bit_count(),len(s))
            while mask:
                lo=x+(mask&-mask).bit_length()-1
                a,b,w,t,z=v[bisect_right(starts,lo)-1]
                probes+=1
                use=mask&((1<<min(W,b-x))-1)
                mask^=use
                aligned=use>>(lo-x)
                # Align relative to the arc directly. A very long straight
                # arc never shifts a mask by the length of its full span.
                if w:
                    trans+=1
                    if z:
                        todo.append((i,t,dep(aligned<<(lo-a),z),s+w))
                    else:
                        todo.append((i,t+lo-a,aligned,s+w))
                else:
                    made.append((i,t+lo-a,aligned,s))
                i+=aligned.bit_count()
    made.sort()
    mass=m+sum(mask.bit_count()*len(w) for _,_,mask,w in made)
    assert mass<=n and probes==trans+len(made)
    if mass<n or not m:return None
    return n,table,made,mark,trans

def decode(R,p,W,T,merge=True,skip=True):
    built=build(R,p,W,T,merge,skip)
    if not built:return plain(bytes(c for c,n in R for _ in range(n)),p)
    n,table,made,(start,offset),_=built
    ix=[z[0] for z in made]
    iy=[z[0] for z in table]
    y=start
    text=bytearray()
    while True:
        a,b,mask,w=made[bisect_right(ix,y)-1]
        text+=w
        q=b+sel(mask,y-a)
        lo,hi,s,letter=table[bisect_right(iy,q)-1]
        text+=letter
        assert lo<=q<hi
        y=s+q-lo
        if y==start:break
    part=text[offset:]+text[:offset]
    return bytes((part*((n+len(part)-1)//len(part)))[:n])

if __name__=='__main__':
    for L,p in [(b'nnbaaa',3),(b'baaba',0),(b'aba',1),(b'aaaa',0)]:
        print(L,p,'=>',decode(runs(L),p,4,2),build(runs(L),p,4,2))
    L,p=b'eefbfdcaa',8
    assert decode(runs(L),p,4,2)==b'fdeafbcea'
    print('gap',L,p,form(runs(L),4,2,True),build(runs(L),p,4,2),build(runs(L),p,4,2,False,False))
    count=fall=0
    for q,lim in [(2,9),(3,7)]:
        for n in range(1,lim+1):
            for src in product(range(q),repeat=n):
                L=bytes(c+97 for c in src)
                R=runs(L)
                for p in range(n):
                    ref=plain(L,p)
                    for W,T in [(4,2),(5,3),(8,4)]:
                        for join,sparse in ((False,False),(True,False),(True,True),(False,True)):
                            assert decode(R,p,W,T,join,sparse)==ref
                            count+=1
                    if p==0:
                        a=build(R,p,4,2)
                        fall+=a is None
    print(count,'ordered subset comparisons,',fall,'p=0 primary-shape declines')
