"""C. Open forests with anonymous unit ports. Label offsets follow LF (backward)."""
from bisect import bisect_right
from collections import Counter
from itertools import product
from fold import runs, plain, Path


def ports(R, p, verbose=False):
    n = sum(w for c,w in R)
    if not 0<=p<n:
        raise ValueError('origPtr')
    end = [0]*257
    for c,w in R:
        end[c+1]+=w
    for i in range(256):
        end[i+1]+=end[i]
    # Nonnegative indices below n are internal. n+i denotes external port i.
    arcs,unit = [],[]
    mark = None
    s = 0
    for c,w in R:
        if w==1:
            if s==p:
                mark = ('U',len(unit),0)
            unit.append((c,end[c],len(unit)))
        else:
            m = (p-s,0) if s<=p<s+w else None
            arcs.append(Path(s,end[c],w,bytes([c]),1,m))
        end[c]+=w
        s+=w

    # The only label on a terminal is its byte. 'send' is stable rank among units.
    send = [0]*len(unit)
    for j,(_,_,i) in enumerate(sorted(unit,key=lambda x:x[1])):
        send[i] = j
    for attr in ('s','t'):
        last=ord0=0
        for lo,w in sorted([(getattr(x,attr),x.w) for x in arcs if getattr(x,attr)<n]+[(n,0)]):
            if last<lo:
                a,b = last,n+ord0
                arcs.append(Path(a,b,lo-last,b'',0) if attr=='s' else Path(b,a,lo-last,b'',0))
                ord0+=lo-last
            last=lo+w
        assert ord0==len(unit)
    done = []
    cost = Counter()
    empty = (b'',None)

    def label(x):
        return x.code,x.mark

    def sub(ctx,lo,w):
        a,m=ctx
        return a, (m[0]-lo,m[1]) if m and lo<=m[0]<lo+w else None

    def cat(x,y):
        a,m=x
        b,k=y
        assert not(m and k)
        return a+b,m or (k and (k[0],len(a)+k[1]))

    size = n
    for turn in range(32):
        if not arcs:
            break
        cost['rounds']+=1
        cost['arcs']+=len(arcs)
        begins={x.s:i for i,x in enumerate(arcs) if x.s<n}
        nxt={}
        for i,x in enumerate(arcs):
            j=begins.get(x.t)
            if j is not None and arcs[j].w==x.w:
                nxt[i]=j
        chains=[]
        seen=set()
        for i in sorted(set(range(len(arcs)))-set(nxt.values())):
            j=i
            ctx=empty
            while True:
                seen.add(j)
                ctx=cat(ctx,label(arcs[j]))
                if j not in nxt:
                    break
                j=nxt[j]
            z=Path(arcs[i].s,arcs[j].t,arcs[j].w,ctx[0],len(ctx[0]),ctx[1])
            (done if z.s>=n and z.t>=n else chains).append(z)
        if len(seen)!=len(arcs):
            return None # closed internal cycle, fall back on original input

        lhs=sorted((x.t,i) for i,x in enumerate(chains) if x.t<n)
        rhs=sorted((x.s,i) for i,x in enumerate(chains) if x.s<n)
        a=b=0
        I,O=[],[]
        pred,succ={},{}
        while a<len(lhs):
            lo=lhs[a][0]
            assert lo==rhs[b][0]
            g=len(I)
            I.append([])
            O.append([])
            u=v=lo
            while True:
                if u<=v:
                    i=lhs[a][1]
                    succ[i]=g,u-lo
                    I[g].append(i)
                    u+=chains[i].w
                    a+=1
                if v<u:
                    i=rhs[b][1]
                    pred[i]=g,v-lo
                    O[g].append(i)
                    v+=chains[i].w
                    b+=1
                if u==v:
                    break
        cost['groups']+=len(I)
        peaks=[(g,g,None) for g in range(len(I)) if len(I[g])>1 and len(O[g])>1]
        base={}
        extent=0
        for i,x in enumerate(chains):
            g=pred[i][0] if i in pred else None
            h=succ[i][0] if i in succ else None
            if (g is None or len(O[g])==1) and (h is None or len(I[h])==1):
                peaks.append((g,h,i))
            if g is not None and h is not None and len(O[g])>1 and len(I[h])>1:
                base[i]=extent
                extent+=x.w
        cost['peaks']+=len(peaks)
        cost['valleys']+=len(base)
        cost['lanes']+=extent

        def leaves(g,up,peak):
            ctx=label(chains[peak]) if up and peak is not None else empty
            if g is None:
                x=chains[peak]
                yield 0,x.s if up else x.t,x.w,ctx
                return
            side=I if up else O
            tree=pred if up else succ
            offsets=succ if up else pred
            stack=[(g,ctx)]
            pos=0
            while stack:
                z,c=stack.pop()
                if z<0:
                    i=~z
                    x=chains[i]
                    yield pos,base.get(i,x.s if up else x.t),x.w,c
                    pos+=x.w
                else:
                    for i in reversed(side[z]):
                        x=chains[i]
                        part=sub(c,offsets[i][1],x.w)
                        if up:
                            part=cat(label(x),part)
                        elif i not in base:
                            part=cat(part,label(x))
                        stack.append((~i if i in base or i not in tree else tree[i][0],part))

        if verbose:
            print('chains',chains,'peaks',peaks,'base',base)
        new=[]
        for g,h,peak in peaks:
            left=list(leaves(g,True,peak))
            right=list(leaves(h,False,peak))
            a=b=0
            while a<len(left):
                l,i,u,x=left[a]
                r,j,v,y=right[b]
                lo=max(l,r)
                w=min(l+u,r+v)-lo
                assert w>0
                c,m=cat(sub(x,lo-l,w),sub(y,lo-r,w))
                z=Path(i+lo-l,j+lo-r,w,c,len(c),m)
                (done if z.s>=n and z.t>=n else new).append(z)
                a+=l+u<=r+v
                b+=r+v<=l+u
                cost['overlays']+=1
            assert b==len(right)
        if extent>=size:
            return None
        arcs,size=new,extent
    if arcs or not unit:
        return None
    done.sort()
    assert sum(x.w for x in done)==len(unit)
    for x in done:
        if x.mark:
            mark=('P',x.s-n+x.mark[0],x.mark[1])
    if verbose:
        print('terms',unit,'send',send,'equations',done,'mark',mark)
    return n,unit,send,done,mark,cost


def decode(R,p,verbose=False):
    g=ports(R,p,verbose)
    if g is None:
        # Explicit exact reference fallback. A production adapter hands the
        # original Runs back intact to its ordinary implementation.
        return plain(b''.join(bytes([c])*w for c,w in R),p),True
    n,unit,send,eq,(kind,i,off),cost=g
    starts=[x.s for x in eq]
    buf=bytearray()
    origin=kind,i
    while True:
        if kind=='U':
            buf.append(unit[i][0])
            i=send[i]
            kind='P'
        else:
            x=eq[bisect_right(starts,n+i)-1]
            assert 0<=n+i-x.s<x.w
            buf+=x.code
            i+=x.t-x.s
            kind='U'
        if (kind,i)==origin:
            break
    cycle=(buf[off:]+buf[:off])[::-1]
    return bytes((cycle*((n+len(cycle)-1)//len(cycle)))[:n]),False


if __name__=='__main__':
    results=Counter()
    for L,p in [(b'nnbaaa',3),(b'bbbbaaaa',2),(b'baaaaaaa',4),(b'abca',2),(b'ccbbbaaa',1)]:
        print(L,p,decode(runs(L),p,True))
    for alpha,bound in [(2,9),(3,7)]:
        for n in range(1,bound+1):
            for t in product(range(alpha),repeat=n):
                L=bytes(t)
                for p in range(n):
                    out,fallback=decode(runs(L),p)
                    assert out==plain(L,p),(L,p,out)
                    results[fallback]+=1
    print(results)
