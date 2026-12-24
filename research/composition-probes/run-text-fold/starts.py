"""M2. Repair overlapping writes solely in monotonically increasing
bucket order, using the origin and exit starts in the M text."""
from fringe import field,build
from itertools import product
from fold import plain,runs
from bisect import bisect_right

def material(R,p,t):
    z=build(R,p,t)
    if not z:return plain(bytes(c for c,n in R for _ in range(n)),p)
    n,leaves,pi,end,seed,_=z
    pad=t-1
    m=pi[-1][1]
    F=[a[0] for a in pi]
    def byte(q):return pi[bisect_right(F,q)-1][3]
    def phys(q):return q+pad*byte(q)[0]
    # Only the oracle creates the explicit map for comparison.
    direct={}
    prog=[None]*(m+256*pad)
    atoms=[]
    z=sorted((i,i+b-a,a) for a,b,i,w in pi)
    j=0
    for a,b,y,w in leaves:
        while a<b:
            u,v,i=z[j]
            q=i+a-u
            start=phys(q)
            c=byte(y)
            h=1
            while a+h<min(v,b) and byte(y+h)==c:h+=1
            for r in range(h):
                assert phys(q+r)==start+r
                direct[start+r]=w+c,phys(y+r)
            atoms.append((start,phys(y),w+c,h))
            for r in range(t):prog[start+r]=w+c,phys(y)+r
            a+=h;y+=h
            if a==v:j+=1
    assert len(direct)==m
    for k,v in direct.items():assert prog[k]==v
    text=seed+byte(end)
    u=phys(end)
    while len(text)<n:
        w,u=prog[u]
        text+=w
    return text[:n]
if __name__=='__main__':
    for L,p in [(b'nnbaaa',3),(b'hbcaafaaaa',1),(b'aba',1)]:
        print(L,p,material(runs(L),p,2))
    count=0
    for q,lim in [(2,9),(3,7)]:
        for n in range(1,lim+1):
            for src in product(range(q),repeat=n):
                L=bytes(src)
                for p in range(n):
                    for t in [2,3,5]:
                        assert material(runs(L),p,t)==plain(L,p)
                        count+=1
    print(count,'start schedules')
