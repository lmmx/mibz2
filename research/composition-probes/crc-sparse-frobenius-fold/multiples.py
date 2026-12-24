# find lowest-degree weight-w multiples of P (constant term 1) : meet in the middle on residues x^i mod P
import sys, itertools
P=0x104C11DB7
N=3300
r=[1]
for i in range(1,N):
    v=r[-1]<<1
    if v>>32: v^=P
    r.append(v)
from array import array
def w4():
    d={}
    # 1+x^a+x^b+x^c=0 -> 1^x^a^x^b = x^c
    pos={v:i for i,v in enumerate(r)}
    best=[]
    import numpy as np
    R=np.array(r,dtype=np.uint64)
    order=np.argsort(R); S=R[order]
    for b in range(2,N):
        t=R[1:b]^R[b]^np.uint64(1)
        k=np.searchsorted(S,t); k=np.minimum(k,N-1)
        hit=np.nonzero(S[k]==t)[0]
        for h in hit:
            c=int(order[k[h]]); a=int(h)+1
            if len({a,b,c})==3 and c>b: best.append((c,b,a))
    best.sort(); return best[:5]
def pairs(maxd):
    m={}
    for i in range(1,maxd):
        for j in range(i+1,maxd): m.setdefault(r[i]^r[j],[]).append((i,j))
    return m
def w5(maxd):
    m=pairs(maxd); out=set()
    for v,l in m.items():
        o=m.get(v^1)
        if o:
            for a in l:
                for b in o:
                    s=frozenset(a+b)
                    if len(s)==4: out.add(tuple(sorted(s,reverse=True)))
    return sorted(out)[:12]
def w6(maxd):
    m=pairs(maxd); out=set()
    for e in range(maxd-1,0,-1):
        for v,l in m.items():
            o=m.get(v^1^r[e])
            if o:
                for a in l:
                    for b in o:
                        s=frozenset(a+b+(e,))
                        if len(s)==5: out.add(tuple(sorted(s,reverse=True)))
        if e<maxd-12: break
    return sorted(out)[:8]
print('w4',w4()); print('w5',w5(420)); print('w6',w6(215))
