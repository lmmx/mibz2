from ex7 import *
R=random.Random(4)
def mix(sels=1000,l=3):
    X=rnd(R,7000,250)+bytes([1])*300+rnd(R,500,200)*2
    c=bz2.compress(X,l); bs,_,_=blocks(c); b=claim(bs[0],sels)
    if len(b)<65600: b=pad(b,(65700-len(b))//4+1)
    return stream([b],l),X
def make2(name,na,nb,apad,a,A,slow=0,aspan=207000):
    ab,_,_=blocks(a); a2=stream([pad(ab[0],apad)],9) if apad else a
    A2=a2+EMPTY()*max(8100,(aspan-len(a2))//14+1)
    Bs=[mix() for _ in range(3)]; bb=[Bs[i%3] for i in range(nb)]
    f=A2*na+b''.join(x[0] for x in bb)
    assert bz2.decompress(f)==A*na+b''.join(x[1] for x in bb)
    open(f'../f/{name}.bz2','wb').write(f); return len(f)
if __name__=='__main__':
    z=open('../worst-w1-valid.bz2','rb').read(); k=z.find(EMPTY()); a=z[:k]; A=bz2.decompress(a)
    for w,na in (2,2),(4,4),(10,8):
        for m,pd in (4,2000000),(8,2000000),(8,4000000):
            make2(f'e8-w{w}-m{m}-{pd}',na,m*na,pd,a,A)
