import sys,random,bz2; sys.path.insert(0,'/home/user/mibz2/target/cfe-fused/review/memory/s')
from bz import *
def rnd(R,k,al): return bytes(R.randrange(al) for _ in range(k))
def pool(R,n,q,l,al,k,kal):
    S=[rnd(R,max(2,int(l*R.uniform(.5,1.5))),al) for _ in range(q)]
    o=bytearray()
    while len(o)<n-k: o+=R.choice(S)
    return bytes(o[:n-k])+rnd(R,k,kal)
def one(A,l,sels):
    z=bz2.compress(A,l); bs,lv,_=blocks(z)
    if len(bs)!=1: return None
    d=parse(bs[0])
    return stream([claim(bs[0],sels) if sels else bs[0]],l),d
