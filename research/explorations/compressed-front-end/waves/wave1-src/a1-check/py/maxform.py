# the cheaper L: descending tokens and one vpmaxub with constant rows; and the strip-width formula up to 21 digits
import random, time
from tokens import shuf, PAIR, plain, mask1, comp
from common import *
def late_max(ranks,seq,W):
    assert W<=239-1
    seq=list(seq)+[0xEE]*(256-len(seq))
    V=[None]*256; V[240:256]=seq[:16]; rest=seq[16:32]; tail=seq[32:]; out=[]
    for a in range(0,len(ranks),W):
        w=ranks[a:a+W]; m=len(w); w=w+[1]*(-m%2)
        x=list(range(240,256)); lists=[x]
        for j in range(0,len(w),2):
            x=shuf(x,PAIR[(min(w[j],16)-1)|(min(w[j+1],16)-1)<<4])
            row=[239-(j+1),239-j]+[0]*14                 # constant, read whatever the ranks are
            x=[max(p,q) for p,q in zip(x,row)]; lists.append(x)
        for j in range(m):
            r=w[j]
            if r<16: continue
            t=lists[j>>1][14 if j&1 and w[j-1]>=15 else 15]; b=V[t]; assert b is not None
            if r<32: v=rest[r-16]; rest=[b]+rest[:r-16]+rest[r-15:]
            else: v=tail[r-32]; tail=[rest[15]]+tail[:r-32]+tail[r-31:]; rest=[b]+rest[:15]
            V[239-j]=v
        out+= [V[lists[(j>>1)+1][1-(j&1)]] for j in range(m)]
        if m==W: V=[None]*240+[V[t] for t in lists[-1]]
    return out
random.seed(9); t0=time.time(); c=0
for it in range(6000):
    A=random.choice([2,3,15,16,17,18,31,32,33,34,40,100,255,256])
    pool=[r for r in (1,2,13,14,15,16,17,18,30,31,32,33,34,63,64,A-1,A//2) if 1<=r<A]
    n=random.choice([1,2,63,64,65,223,224,225,300,500]); k=random.random()
    rk=[random.choice(pool) if k<.6 else random.randrange(1,A) for _ in range(n)]
    seq=random.sample(range(256),A)
    want=plain(rk,seq)[0]
    for W in (64,224): assert late_max(rk,seq,W)==want
    c+=1
print('max form: random cases',c,'ok',round(time.time()-t0,1),'s')
n=0
for i in (73,20,120,300,375):
    sy,p,rows,big,seq=block(i); rk=[int(x)-1 for x in sy if x>=2]; assert late_max(rk,seq,224)==plain(rk,seq)[0]; n+=len(rk)
print('max form: real literals',n,'ok')
# strip width: W = bts(bzhi(mask of RUNB, k), k), k digits
c=0
for k in range(0,22):
    for _ in range(4000 if k>11 else 2**k):
        d=[random.randrange(2) for _ in range(k)] if k>11 else [c2>>i&1 for i in range(k)] if (c2:=_) is not None else 0
        want=1+sum((1+x)<<i for i,x in enumerate(d))
        got=sum(x<<i for i,x in enumerate(d))|1<<k
        assert got==want; c+=1
print('strip width formula',c,'digit strings of 0..21 ok')
