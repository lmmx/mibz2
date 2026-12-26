# Phase S: width/strip logic by byte tables. Doubled widths. Exhaustive over 3^21-ish classes + all real symbols
import numpy as np, itertools, sys
from common import *
# trit c = min(s,2). p = c1 | c2<<2, index 0..10
TA=np.zeros(16,np.uint8); TM=np.zeros(16,np.uint8); TB=np.zeros(16,np.uint8)
for c1 in range(3):
    for c2 in range(3):
        k=c1|c2<<2
        if c1==2: TA[k]=2*1                                   # no digit
        elif c2==2: TA[k]=2*(1+(c1+1))
        else: TA[k]=2*(1+(c1+1)+2*(c2+1)); TM[k]=0xFF
        if c1==2: TB[k]=0
        elif c2==2: TB[k]=2*4*(c1+1)
        else: TB[k]=2*(4*(c1+1)+8*(c2+1))
print('TA',TA[:11].tolist()); print('TM',TM[:11].tolist()); print('TB',TB[:11].tolist())
def widths(s):
    """s: symbols with >=5 bytes of padding (value>=2) after the end; returns doubled width per position (0=strip), garbage at digits"""
    n=len(s)-5
    x=[np.minimum(s[k:k+n],2) for k in range(6)]
    p12=x[1]|(x[2]<<2); p34=x[3]|(x[4]<<2)
    w=(TA[p12]+(TB[p34]&TM[p12])).astype(np.uint8)
    t5=np.where(s[5:5+n]>=2,0,2-s[5:5+n]).astype(np.uint8)   # vpsubusb(2,s)
    assert w.max()<=62
    strip=(w.astype(np.int8)+t5.astype(np.int8))>32           # signed compare is safe: <=64
    return np.where(strip,0,w).astype(np.uint8)
def ref(s,m):
    pos=np.flatnonzero(s[:m]>=2); out=np.zeros(len(pos),np.int64)
    nxt=np.append(pos[1:],m); k=nxt-pos-1
    for d in range(0,int(k.max())+1 if len(k) else 0):
        sel=k>d; out[sel]+=(1+s[pos[sel]+1+d].astype(np.int64))<<d
    return pos,out+1,k
# exhaustive: every digit string of 0..21 digits is too many beyond ~12; do all up to 12, then random to 21
def check(syms):
    m=len(syms); s=np.concatenate([syms,np.full(64,255,np.uint8)])
    w=widths(s); pos,r,k=ref(s,m)
    want=np.where(r<=16,2*r,0)
    bad=np.flatnonzero(w[pos]!=want)
    assert len(bad)==0,(bad[:5],w[pos][bad[:5]],want[bad[:5]])
    return len(pos),int((r>16).sum()),int(k.max()) if len(k) else 0
parts=[]
for K in range(0,13):
    a=np.array(list(itertools.product([0,1],repeat=K)),np.uint8).reshape(2**K,K)
    for follow in (2,3,127,128,255):
        parts.append(np.hstack([np.full((2**K,1),follow,np.uint8),a]).ravel())
rng=np.random.default_rng(1)
for K in range(13,22):
    a=rng.integers(0,2,(4000,K)).astype(np.uint8); a[0]=0;a[1]=1
    parts.append(np.hstack([np.full((4000,1),2,np.uint8),a]).ravel())
print('synthetic',check(np.concatenate(parts)))
tl=ts=0;mk=0
for i in range(len(IDX)):
    s,p,rows,big,seq=block(i)
    a,b,c=check(np.asarray(s)); tl+=a;ts+=b;mk=max(mk,c)
print('real: literals',tl,'strips',ts,'longest digits',mk)
