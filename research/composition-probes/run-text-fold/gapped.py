"""K. Text windows with a monotone, not necessarily adjacent, image."""
from bisect import bisect_right
from itertools import product
from halo import strips
from fold import runs,plain

def trim(table,B,G):
    # Each entry is (start, end, displacement, word). Any good window
    # may be extended through the translation atoms containing its ends.
    ret=[]
    i=0
    while i<len(table):
        j=i+1
        while j<len(table) and table[j][0]==table[j-1][1] and table[j][3]==table[i][3]:
            assert table[j][2]>table[j-1][2]
            j+=1
        e=i
        last=i
        for k in range(i,j):
            while e<j and table[e][2]-table[k][2]<=G:
                e+=1
            if table[e-1][1]-table[k][0]>=B:
                ret.extend(table[max(k,last):e])
                last=e
        i=j
    return ret

def powers(R,B,G,depth):
    v=trim(sorted(strips(R)),B,G)
    d=1
    while d<=depth:
        yield v
        if d*2>depth:break
        after=[]
        ends=[b for a,b,k,w in v]
        for a,b,k,w in v:
            j=bisect_right(ends,a+k)
            while j<len(v) and v[j][0]<b+k:
                s,e,l,z=v[j]
                after.append((max(a,s-k),min(b,e-k),k+l,w+z))
                j+=1
        v=trim(after,B,G)
        d*=2

def packets(v,W=64):
    result=[]
    for a,b,d,w in v:
        while a<b:
            if result and result[-1][1]==a and result[-1][-1]==w and a+d-result[-1][2]<W:
                s,_,x,mask,_=result.pop()
            else:
                s,x,mask=a,a+d,0
            t=min(b,x+W-d)
            mask|=((1<<(t-a))-1)<<(a+d-x)
            result.append((s,t,x,mask,w))
            a=t
    return result

def select(mask,k):
    for i in range(k):mask&=mask-1
    return (mask&-mask).bit_length()-1

def decode(R,p,B,G,depth,W=64,check=False):
    n=sum(w for c,w in R)
    if not 0<=p<n:raise ValueError('origPtr')
    levels=list(powers(R,B,G,depth))
    full=sorted(strips(R))
    book=[]
    for v in [full]+levels[1:]:
        t=packets(v,W)
        book.append(([x[0] for x in t],t))
    if check:
        a={i:(i+d,w) for lo,hi,d,w in full for i in range(lo,hi)}
        for v in levels:
            actual={i:(i+d,w) for lo,hi,d,w in v for i in range(lo,hi)}
            want={}
            for i in range(n-B+1):
                x,y=a[i],a[i+B-1]
                if x[1]==y[1] and y[0]-x[0]-(B-1)<=G:
                    for j in range(i,i+B):
                        want[j]=a[j]
            assert actual==want,(R,B,G,v,actual,want)
            a={i:(a[j][0],w+a[j][1]) for i,(j,w) in a.items()}
    x=p
    out=bytearray()
    count=0
    while len(out)<n:
        for starts,v in reversed(book):
            j=bisect_right(starts,x)-1
            if j>=0 and x<v[j][1]:
                s,t,y,m,w=v[j]
                out.extend(w)
                x=y+select(m,x-s)
                count+=1
                break
        else:raise AssertionError
    return bytes(out[:n]),count

if __name__=='__main__':
    def full(R,p,n):
        f={i:i+d for a,b,d,w in strips(R) for i in range(a,b)}
        x=f[p]; k=1
        while x!=p:
            x=f[x]; k+=1
        return k==n
    for L,p in [(b'nnbaaa',3),(b'aba',1),(b'aaaa',0)]:
        print(L,p,decode(runs(L),p,2,3,8))
    cnt=0
    shown=False
    for q,lim in [(2,9),(3,7)]:
        for n in range(1,lim+1):
            for src in product(range(q),repeat=n):
                L=bytes(c+97 for c in src)
                for p in range(n):
                    ref=plain(L,p)
                    for b,g,k in [(2,0,3),(2,2,4),(3,4,6),(4,20,64)]:
                        text,v=decode(runs(L),p,b,g,8,k,p==0)
                        assert text==ref
                        cnt+=1
                        if g==0:old=v
                        if g==2 and v<old and not shown and full(R=runs(L),p=p,n=n):
                            print('saves',L,p,b,g,k,ref,old,v,list(powers(runs(L),b,g,8)))
                            shown=True
    print(cnt,'gapped comparisons')
