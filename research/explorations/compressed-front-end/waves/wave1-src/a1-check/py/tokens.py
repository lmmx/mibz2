# Phase L in token space against a plain move-to-front; pure Python, byte-exact vpshufb semantics
import sys, random, time
from common import *
def shuf(x,m): return [0 if k&0x80 else x[k&15] for k in m]
def mask1(r):            # one move of rank r (1..15, or 16 = deep: hole at 0, entry 15 falls off)
    return [0x80]+list(range(15)) if r>=16 else [r]+list(range(r))+list(range(r+1,16))
def comp(a,b):           # shuffle by a then by b
    return [0x80 if k&0x80 else a[k] for k in b]
PAIR=[comp(mask1(1+(k&15)),mask1(1+(k>>4))) for k in range(256)]   # k = min(r1,16)-1 | (min(r2,16)-1)<<4
def plain(ranks,seq):
    l=list(seq); out=[]
    for r in ranks:
        c=l.pop(r); l.insert(0,c); out.append(c)
    return out,l
def late(ranks,seq,W,rule=None,stats=None):
    """ranks all >=1. returns labels and the final list. rule(r1)-> which entry of the pair's input list the second literal pushes out"""
    if rule is None: rule=lambda r1: 14 if r1>=15 else 15
    seq=list(seq)+[0xEE]*(256-len(seq))
    V=seq[:16]+[None]*W; rest=seq[16:32]; tail=seq[32:]      # rest: places 16..31, tail: 32..
    out=[]
    n=len(ranks)
    for a in range(0,n,W):
        w=ranks[a:a+W]; m=len(w); w=w+[1]*(-m%2)             # an odd end is padded; its list is not read again
        x=list(range(16)); lists=[x]
        # L: two moves a step, no byte known
        for j in range(0,len(w),2):
            c1=min(w[j],16)-1; c2=min(w[j+1],16)-1
            x=shuf(x,PAIR[c1|c2<<4])
            tok=[0]*16
            if c2==15: tok[0]=16+j+1
            if c1==15: tok[1]=16+j
            assert all(not(p and q) for p,q in zip(x,tok))    # the hole is the only place or-ed (x is 0 there)
            x=[p|q for p,q in zip(x,tok)]
            lists.append(x)
        # deep literals alone, in order
        for j in range(m):
            r=w[j]
            if r<16: continue
            L=lists[j>>1]                                    # the pair's input list
            e=15 if j&1==0 else rule(w[j-1])
            t=L[e]
            b=V[t]; assert b is not None
            if stats is not None:
                stats['deep']+=1; stats['fell is a hole of this window']+= t>=16
                stats['odd, r1=15']+= (j&1 and w[j-1]==15); stats['odd, r1 deep']+= (j&1 and w[j-1]>=16); stats['rank>=32']+=r>=32
            if r<32:
                v=rest[r-16]; rest=[b]+rest[:r-16]+rest[r-15:]
            else:
                v=tail[r-32]; tail=[rest[15]]+tail[:r-32]+tail[r-31:]; rest=[b]+rest[:15]
            V[16+j]=v
        for j in range(m):
            t=lists[(j>>1)+1][1-(j&1)]; out.append(V[t])
        if m==W:
            V=[V[t] for t in lists[-1]]+[None]*W
        else: V=None
        if stats is not None: stats['windows']+=1
    return out,(V,rest,tail)
if __name__=='__main__':
    from collections import Counter
    random.seed(5)
    # adversarial: heavy on ranks 14..17, 31..33, small and large alphabets
    t0=time.time(); cases=0
    for it in range(3000):
        A=random.choice([2,3,15,16,17,18,31,32,33,34,40,100,255,256])
        pool=[r for r in (1,2,13,14,15,16,17,18,30,31,32,33,34,63,64,A-1,A//2) if 1<=r<A]
        kind=random.random()
        n=random.choice([1,2,63,64,65,223,224,225,300,500])
        rk=[random.choice(pool) if kind<.6 else random.randrange(1,A) for _ in range(n)]
        seq=random.sample(range(256),A)
        want,_=plain(rk,seq)
        for W in (64,224,240):
            got,_=late(rk,seq,W); assert got==want,(A,n,W)
        cases+=1
    print('random cases',cases,'x 3 window sizes ok',round(time.time()-t0,1),'s')
    # what goes wrong with a wrong rule
    for name,rule in (('always 15',lambda r:15),('14 iff r1>=16',lambda r:14 if r>=16 else 15)):
        bad=0
        for it in range(300):
            A=100; rk=[random.randrange(1,40) for _ in range(224)]; seq=list(range(A))
            bad+= late(rk,seq,64,rule)[0]!=plain(rk,seq)[0]
        print('rule',name,': wrong in',bad,'of 300')
    s=Counter(); tot=0; blocks=[int(x) for x in sys.argv[1:]] or [73,74,20,120,300]
    for i in blocks:
        sy,p,rows,big,seq=block(i); rk=[int(x)-1 for x in sy if x>=2]
        want,_=plain(rk,seq)
        for W in (64,224):
            got,_=late(rk,seq,W,None,s if W==64 else None); assert got==want
        tot+=len(rk)
    print('real blocks',blocks,'literals',tot,'ok;',dict(s))
