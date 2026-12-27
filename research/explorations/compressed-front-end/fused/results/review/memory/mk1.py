import sys,random,bz2; sys.path.insert(0,'.')
from bz import *
random.seed(5)
def per(n): return b'aaaabbbb'*(n//10)
def one(n,k,l,sels):
    A=per(n-k)+bytes(random.randrange(256) for _ in range(k-300))+b''
    z=bz2.compress(A,l); bs,lv,_=blocks(z); assert len(bs)==1
    d=parse(bs[0]); print('block',l,'sels',d['sels'],'bits',len(bs[0]),'alpha',d['n']+2)
    return stream([claim(bs[0],sels)],l),A
def one255(n,k,l,sels,al=200):
    A=per(n-k)+bytes(random.randrange(al) for _ in range(k-300))
    z=bz2.compress(A,l); bs,lv,_=blocks(z); assert len(bs)==1
    d=parse(bs[0]); print('block',l,'sels',d['sels'],'bits',len(bs[0]),'alpha',d['n']+2)
    return stream([claim(bs[0],sels)],l),A
a,A=one255(850000,9000,9,18002)
b,B=one255(8000,8000,3,1000)
f=a+EMPTY()*8300+b+EMPTY()*500
assert bz2.decompress(f)==A+B
open('../f/m1.bz2','wb').write(f); print(len(f))
open('../f/m1a.bz2','wb').write(a+EMPTY()*8300)
