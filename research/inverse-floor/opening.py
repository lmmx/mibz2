from collections import Counter
from tolls import read
import numpy as np

D=411431400
L=10
MASK=(1<<50)
a=read("reorder")
def jobs():
    groups=[];raw=w=n=0
    b=[]
    for j,x in enumerate(a*4):
        raw+=x["n"];w+=x["work"];n+=x["decoded"]
        if x["n"]>=450000:b.append(j%431)
        if raw>=450000:
            assert len(b)==1
            groups.append((w,n));raw=n=w=0;b=[]
    assert not b and n==60 and w==80
    groups.append((w,n));assert len(groups)==933
    return groups
def free(b):
    items=jobs()
    allowed=L*D-sum(w for w,n in items[:-1])
    reserve=0 if b==0 else sum(min(j+1,L)*((n+b-1)//b) for j,(_,n) in enumerate(items[-L-1:]))
    return allowed-reserve
def csum(x,w=9):return (x+w-1)//w
def changed():
    t=np.loadtxt("compulsory.tsv",skiprows=1,dtype=np.int64)[:,3]
    return np.array([np.maximum(t-16*i,0).sum() for i in range(432)],dtype=np.int64)
def main():
    raw=np.loadtxt("opening.tsv",skiprows=1,dtype=np.int64)
    assert raw.shape==(233,236)
    ids,n,v=raw[:,:3].T
    assert all(x["k"]==k and x["n"]>=450000 for x,k in zip([a[i] for i in ids],n))
    assert (n-v<=16).all()
    h=raw[:,3:]
    assert (h.T==h).all() and not h.diagonal().sum()
    pairs=v[:,None]+v-h
    np.fill_diagonal(pairs,MASK)
    lo=[int(v.min()),int(pairs.min())]
    triples=MASK
    for i in range(len(ids)):
        once=pairs[i]+pairs[i,:,None]-v[i]
        trial=once-h
        np.fill_diagonal(trial,MASK)
        triples=min(triples,int(trial.min()))
    lo.append(triples)
    print("visits",n.min(),n.max(),"largest pair intersection",h.max(),"min demand",lo)
    print("first-worker delays with free sharing")
    for width in [8,9,16,17]:
        ready=[csum(lo[j//4],width*L) for j in range(10)]
        own=[csum((j+1)*lo[0],width*L) for j in range(10)]
        print(width,ready,sum(ready),"headroom at 11",free(11)-sum(ready),"independent",sum(own))
    changes=changed()
    charges=csum(changes)
    print("consumer B, allowance, h to escape flexible prefilled certificate, h=10,20,30 minimum overlaps")
    for b in [10,11,12,13,14,16,20,24,32,48,64,128,0]:
        left=free(b)
        option=np.flatnonzero(charges<=left)
        print(b,left,option[0] if len(option) else "-",*[round(max(0,1-left/charges[j])*100,6) if left>=0 else "ruled" for j in [10,20,30]])
if __name__=='__main__':main()
