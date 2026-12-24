"""G. Power-of-two histories on a regular grid in the original rank space."""
from itertools import product
from fold import runs,plain


def prepare(R,p,B,limit,rev):
    n=sum(w for c,w in R)
    if not 0<=p<n or B<2:
        raise ValueError('origPtr or grid')
    off=[0]*257
    for c,w in R:
        off[c+1]+=w
    for i in range(256):
        off[i+1]+=off[i]
    intervals=[]
    s=0
    for c,w in R:
        t=off[c]
        off[c]+=w
        x,y=(t,s) if rev else (s,t)
        intervals.append((x,x+w,y,c))
        s+=w
    intervals.sort()
    pages=[]
    active={}
    joint=set()
    i=0
    for j,lo in enumerate(range(0,n,B)):
        while lo>=intervals[i][1]:
            i+=1
        x,end,y,c=intervals[i]
        if end>=lo+B and (rev or not lo<=p<lo+B):
            entry=(y-x,bytes([c]))
            active[j]=entry
            pages.append(entry)
            if j-1 in active and x<=lo-B:
                joint.add(j-1)
        else:
            cells=[]
            for q in range(lo,min(lo+B,n)):
                if q>=intervals[i][1]:
                    i+=1
                a,b,t,c=intervals[i]
                cells.append((t-a,bytes([c])))
            pages.append(cells)

    d=1
    while 2*d<=limit and active:
        new={}
        common=set()
        for j,(shift,word) in active.items():
            b,z=divmod(j*B+shift,B)
            if b not in active or (z and b not in joint):
                continue
            inc,second=active[b]
            new[j]=(shift+inc,word+second)
            pages[j]=new[j]
            # Nonzero offset: the covers of two adjacent pages share
            # the same middle cell page. Aligned: test the shared cut.
            if j-1 in new and j-1 in joint and (z or b-1 in joint):
                common.add(j-1)
        active,joint=new,common
        d*=2
    return pages


def invert(R,p,B=4,limit=32,rev=True):
    pages=prepare(R,p,B,limit,rev)
    n=sum(w for c,w in R)
    q=p
    out=bytearray()
    while len(out)<n:
        b,k=divmod(q,B)
        a=pages[b]
        step,word=a[k] if isinstance(a,list) else a
        q+=step
        out+=word
        if not rev and q==p:
            out.reverse()
            return bytes((out*((n+len(out)-1)//len(out)))[:n])
    assert rev
    return bytes(out[:n])


if __name__=='__main__':
    for L,p,B in [(b'nnbaaa',3,2),(b'ccccaaaabbbb',2,2),(b'baaaaaaaaa',0,2),
                  (b'bbaaaaaccc',4,2),(b'aba',1,2)]:
        print(L,p,B,prepare(runs(L),p,B,8,True),invert(runs(L),p,B,8))
    tests=0
    for q,m in [(2,9),(3,7)]:
        for n in range(1,m+1):
            for seq in product(range(q),repeat=n):
                L=bytes(seq)
                for p in range(n):
                    ref=plain(L,p)
                    for B,rev in product((2,3,5),(True,False)):
                        got=invert(runs(L),p,B,16,rev)
                        assert got==ref,(L,p,B,rev,ref,got)
                        tests+=1
    print(tests,'comparisons')
