from fam import *
import sys
def B(sels=1000,pairs=16500,l=3):
    X=bytes(range(65,75))*3; c=bz2.compress(X,l); bs,_,_=blocks(c); b=pad(claim(bs[0],sels),pairs); assert len(b)>65536; return b,X
def build(name,w,na,nb,apad,bpad,span,a,A,check=True):
    ab,l,_=blocks(a); a2=stream([pad(ab[0],apad)],9)
    bs=[B(pairs=bpad)]*nb; b=stream([x[0] for x in bs],3); X=b''.join(x[1] for x in bs)
    e1=max(8100,(span-len(a2))//14+1)
    f=(a2+EMPTY()*e1)*na+b
    if check: assert bz2.decompress(f)==A*na+X
    open(f'../f/{name}.bz2','wb').write(f); return len(f)
if __name__=='__main__':
    z=open('../worst-w1-valid.bz2','rb').read(); k=z.find(EMPTY()); a=z[:k]; A=bz2.decompress(a)
    print(build('e6-w1',1,1,1,0,16500,207000,a,A))
    for w in (2,4,10):
        print(build(f'e6-w{w}-s',w,w,w,150000,16500,207000,a,A))       # little padding, the estimate of the output as small as may be
        print(build(f'e6-w{w}-p',w,w,w,4000000,1000000,207000,a,A))    # much padding: everybody has one of each
