from ex6 import *
def raw(l,sels,pairs):
    X=bytes(range(65,75))*3; c=bz2.compress(X,l); bs,_,_=blocks(c)
    return stream([pad(claim(bs[0],sels),pairs)],l),X
def make(name,w,p,na,nb,ppad,apad,bpad,aspan,a,A):
    P,XP=raw(1,40,ppad); B,XB=raw(3,1000,bpad)
    ab,_,_=blocks(a); a2=stream([pad(ab[0],apad)],9) if apad else a
    f=P*p+(a2+EMPTY()*max(8100,(aspan-len(a2))//14+1))*na+B*nb
    assert bz2.decompress(f)==XP*p+A*na+XB*nb
    open(f'../f/{name}.bz2','wb').write(f); return len(f)
if __name__=='__main__':
    z=open('../worst-w1-valid.bz2','rb').read(); k=z.find(EMPTY()); a=z[:k]; A=bz2.decompress(a)
    for w in (2,4,10):
        make(f'e7-w{w}-pab4',w,w,w,4*w,4000000,0,16500,207000,a,A)
        make(f'e7-w{w}-ab6',w,0,w,6*w,4000000,2000000,16500,207000,a,A)
        make(f'e7-w{w}-pab6x',w,w,w,3*w,4000000,150000,66000,207000,a,A)
