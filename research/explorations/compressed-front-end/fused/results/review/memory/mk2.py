import sys,random,bz2; sys.path.insert(0,'/home/user/mibz2/target/cfe-fused/review/memory/s')
from bz import *
random.seed(5)
def per(n): return b'aaaabbbb'*(n//10)
def one(n,k,rep,l,sels,al=200):
    A=per(n-k*rep)+bytes(random.randrange(al) for _ in range(k))*rep
    z=bz2.compress(A,l); bs,lv,_=blocks(z); assert len(bs)==1
    d=parse(bs[0]); print('block',l,'sels',d['sels'],'bits',len(bs[0]),'alpha',d['n']+2)
    return stream([claim(bs[0],sels)],l),A
a,A=one(880000,int(sys.argv[1]),2,9,18002)
b,B=one(16000,8000,2,3,1000)
f=a+EMPTY()*8300+b+EMPTY()*500
assert bz2.decompress(f)==A+B
open('../f/m2.bz2','wb').write(f); print(len(f))
open('../f/m2a.bz2','wb').write(a+EMPTY()*8300)
