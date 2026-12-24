"""Packed H2 interface. Offline reference uses explicit O and I for clarity."""
from itertools import product
from overlap import system, strips
from fold import runs,plain

def program(R,p,B):
    z=system(R,p,B)
    if z is None:
        return None
    equations,suffix=z
    def ready(q):
        fits=[u for u in equations if u[0]<=q<u[0]+u[2]+B-1]
        s,t,_,a=max(fits,key=lambda x:len(x[3])) if fits else suffix(q,1)
        return q+t-s,a
    edges=[]
    for lo,hi,d,c in sorted(strips(R)):
        for x in range(lo,hi):
            if min(x-lo,hi-1-x)<B-1:
                edges.append((x,x+d,c))
    rank={x:i for i,(x,q,c) in enumerate(edges)}
    root,word=ready(p)
    table=[]
    for x,q,c in edges:
        y,v=ready(q)
        table.append((c+v,rank[y]))
    return word,rank[root],table

def inverse(L,p,B):
    code=program(runs(L),p,B)
    if not code:
        return plain(L,p)
    word,i,table=code
    while len(word)<len(L):
        v,i=table[i]
        word+=v
    return word[:len(L)]
if __name__=='__main__':
    for L,p,B in [(b'nnbaaa',3,2),(b'baaaaaaaaa',0,3),(b'aba',1,2),(b'aaaa',3,2)]:
        print(L,p,B,program(runs(L),p,B),inverse(L,p,B))
    count=0
    for q,m in [(2,9),(3,7)]:
        for n in range(1,m+1):
            for seq in product(range(q),repeat=n):
                L=bytes(seq)
                for p in range(n):
                    ref=plain(L,p)
                    for b in (2,3,5):
                        assert inverse(L,p,b)==ref
                        count+=1
    print(count,'direct edge comparisons')
