"""Direct band discovery by bottleneck width, LF or inverse. No inverse text samples."""
from bisect import bisect_right
from collections import Counter
from itertools import product
from fold import plain, runs


def ray(R, p, reverse=False, prefix=False):
    n=sum(w for c,w in R)
    if not 0<=p<n:
        raise ValueError('origPtr')
    hist=[0]*257
    for c,w in R:
        hist[c+1]+=w
    for i in range(256):
        hist[i+1]+=hist[i]
    wires=[]
    units=[]
    start=None
    s=0
    for c,w in R:
        t=hist[c]
        hist[c]+=w
        a,b=(t,s) if reverse else (s,t)
        if w==1:
            units.append((a,b,c))
        else:
            wires.append((a,w,b,c))
        s+=w
    if not units:
        return None
    units.sort()
    order=sorted(range(len(units)),key=lambda j:units[j][1])
    terms=[None]*len(order)
    for rank,j in enumerate(order):
        a,b,c=units[j]
        if a==p:
            start=(True,j,0)
        terms[j]=(c,rank)

    def holes(key):
        last=d=0
        for x,w in sorted([(v[key],v[1]) for v in wires]+[(n,0)]):
            if last<x:
                yield last,x-last,d,None
                d+=x-last
            last=x+w
    field=sorted(wires+list(holes(0)))
    pos=[v[0] for v in field]
    cost=Counter()
    done=[]
    for x,w,src,_ in holes(2):
        off=0
        # Entries (rightmost valid offset exclusive, affine shift, label, mark).
        # All preceding full path leaves are ordered by the source interval.
        stack=[]
        while off<w:
            if not prefix:
                stack.clear()
            while stack and stack[-1][0]<=off:
                stack.pop()
                cost['pops']+=1
            hi,shift,_,m=stack[-1] if stack else (w,x,None,None)
            while True:
                u=shift+off
                j=bisect_right(pos,u)-1
                lo,size,to,c=field[j]
                cost['locates']+=1
                hi=min(hi,lo+size-shift)
                if c is None:
                    break
                if shift+off<=p<shift+hi:
                    m=p-shift,len(stack)
                shift+=to-lo
                stack.append((hi,shift,c,m))
                cost['pushes']+=1
                if len(stack)>n:
                    return None
            if m and off<=m[0]<hi:
                start=(False,src+m[0],m[1])
            word=bytes(v[2] for v in stack)
            done.append((src+off,to+u-lo,hi-off,word))
            cost['H']+=len(word)
            cost['mass']+=(hi-off)*len(word)
            if cost['mass']+len(units)>n:
                return None
            off=hi
    if cost['mass']+len(units)!=n or not start:
        return None
    return terms,done,start,cost


def invert(R,p,reverse=False,prefix=False):
    g=ray(R,p,reverse,prefix)
    if g is None:
        return plain(b''.join(bytes([c])*w for c,w in R),p),True
    terms,eqs,(term,i,off),cost=g
    n=sum(w for c,w in R)
    starts=[x[0] for x in eqs]
    out=bytearray()
    origin=(term,i)
    while True:
        if term:
            c,i=terms[i]
            out.append(c)
        else:
            a,b,w,word=eqs[bisect_right(starts,i)-1]
            assert a<=i<a+w
            out+=word
            i+=b-a
        term=not term
        if (term,i)==origin:
            break
    # Plain walks Psi beginning at p. Reverse only the LF cycle,
    # then repeat the resulting forward period and truncate.
    cycle=out[off:]+out[:off]
    if not reverse:
        cycle.reverse()
    return bytes((cycle*((n+len(out)-1)//len(out)))[:n]),False


if __name__=='__main__':
    tests=Counter()
    for L,p in [(b'nnbaaa',3),(b'bbbbaaaa',2),(b'baaaaaaa',4),(b'abca',2),(b'ccbbbaaa',1)]:
        for rev in (False,True):
            print(L,p,rev,ray(runs(L),p,rev,True))
    for q,limit in [(2,9),(3,7)]:
        for n in range(1,limit+1):
            for l in product(range(q),repeat=n):
                L=bytes(l)
                for p in range(n):
                    value=plain(L,p)
                    for rev,pref in product((False,True),repeat=2):
                        x,fallback=invert(runs(L),p,rev,pref)
                        assert x==value,(L,p,value,rev,pref,x)
                        tests[rev,pref,fallback]+=1
    print(tests)
