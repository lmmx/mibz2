import sys,random,bz2; sys.path.insert(0,'/home/user/mibz2/target/cfe-fused/review/memory/s')
from bz import *
random.seed(5)
def rnd(k,al): return bytes(random.randrange(al) for _ in range(k))
def one(A,l,sels):
    z=bz2.compress(A,l); bs,lv,_=blocks(z); assert len(bs)==1,len(bs)
    d=parse(bs[0]); print('block',l,'sels',d['sels'],'bits',len(bs[0]),'alpha',d['n']+2)
    return stream([claim(bs[0],sels)],l),A
def main(n,k,rep,period,k2,rep2,name,al=200):
    P=rnd(period,al)
    A=(P*(n//period+1))[:n-k*rep]+rnd(k,al)*rep
    a,A=one(A,9,18002)
    b,B=one(rnd(k2,al)*rep2,3,1000)
    f=a+EMPTY()*8300+b+EMPTY()*500
    assert bz2.decompress(f)==A+B
    open(f'../f/{name}.bz2','wb').write(f)
if __name__=='__main__':
    main(825000,8000,2,50,8000,1,'m3a')
    main(825000,8000,2,50,4000,1,'m3b')
    main(825000,8000,2,1000,8000,1,'m3c')
    main(825000,4000,4,50,8000,1,'m3d')
