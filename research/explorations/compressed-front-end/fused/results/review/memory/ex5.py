from fam import *
import os
R=random.Random(9)
z=open('../f/e4-56-3-200-200-5000-0-mix.bz2','rb').read(); k=z.find(EMPTY()); a=z[:k]; A=bz2.decompress(a)
def B(R):
    X=rnd(R,8000,250)+bytes([1])*300+rnd(R,500,200)*2
    c=bz2.compress(X,3); bs,_,_=blocks(c); b=claim(bs[0],1000); assert len(b)>65536,len(b); return b,X
for w,nb in [(2,4),(2,6),(4,8),(4,12),(10,20),(10,30)]:
    bs=[B(R) for _ in range(nb)]; b=stream([x[0] for x in bs],3); X=b''.join(x[1] for x in bs)
    # the estimate: 4 times what stands before the next candidate for a stream of one block; 24 times for those of the last stream
    share=[len(a)+14*0 for _ in range(w)]
    e1=(828000-4*len(a))//4//14
    f=(a+EMPTY()*e1)*w+b
    assert bz2.decompress(f)==A*w+X
    open(f'../f/e5-w{w}-{nb}.bz2','wb').write(f); print(w,nb,len(f))
