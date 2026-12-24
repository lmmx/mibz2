"""M3. Compute a split cyclic string and spell it in one order."""
from fringe import build, runs, plain
from itertools import product


def split(R,p,t,s,show=False):
    z=build(R,p,t)
    if not z:return None
    n,leaves,pi,y0,seed,_=z
    terminal=[(i+x-a,c) for a,b,i,c in pi for x in range(a,b)]
    words=[(y+x-a,w) for a,b,y,w in leaves for x in range(a,b)]
    m=len(terminal)
    if m<s:return None
    arcs={}
    for x,(i,_) in enumerate(terminal):
        q,w=words[i]
        arcs[x]=(q,w+terminal[q][1])
    cuts=[(y0+j*m//s)%m for j in range(s)]
    pieces={}
    for a in cuts:
        q,w=arcs[a]
        while q not in cuts:
            q,v=arcs[q]
            w+=v
        pieces[a]=q,w
    if show:print('arcs',arcs,'cuts',cuts,'pieces',pieces)
    out=seed+terminal[y0][1]
    q=y0
    for j in range(s):
        q,w=pieces[q]
        out+=w
        if q==y0 and j!=s-1:return None
    if q!=y0 or len(out)!=n+len(seed)+1:return None
    assert out[n:]==out[:len(seed)+1]
    if show:print('spelling',out,'clipped',out[:n])
    return out[:n]


if __name__=='__main__':
    assert split(runs(b'hbcaafaaaa'),4,3,4,True)==b'afahaacaba'
    counts=[0,0]
    for q,lim in [(2,9),(3,7)]:
        for n in range(1,lim+1):
            for src in product(range(q),repeat=n):
                L=bytes(src)
                for p in range(n):
                    for t in (2,3,5):
                        a=split(runs(L),p,t,4)
                        counts[a is not None]+=1
                        if a is not None:assert a==plain(L,p)
    print(counts,'fallback / exact')
