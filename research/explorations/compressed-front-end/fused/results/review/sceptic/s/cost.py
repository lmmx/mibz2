from mem4 import *
import bz2, numpy as np
def noisy(n,p,al,ctx,seed):
    g=np.random.default_rng(seed); nxt=g.integers(0,al,size=(ctx,)); o=np.empty(n,dtype=np.uint8); u=g.random(n); v=g.integers(0,al,n); s=0
    for i in range(n):
        c=int(nxt[s]) if u[i]<p else int(v[i]); o[i]=c; s=(s*al+c)%ctx
    return (o+97).tobytes()
if __name__=='__main__':
    # a: blocks that the front makes to the end and is then refused, for many rows in short runs
    for p,al in ((.93,6),(.90,6),(.95,4)):
        d=noisy(890_000,p,al,al**5,1); z=bz2.compress(d,9); open(F+'refused-%d-%d.bz2'%(p*100,al),'wb').write(z)
        L,_=bwt(rle1(d)); n=len(L); s=mtf(L)[1]; lit=sum(x>1 for x in s); import itertools
        m=sum(k for k in (sum(1 for _ in g) for _,g in itertools.groupby(L)) if k<=16); print(p,al,n,'symbols',len(s),'literals %.3f'%(lit/n),'rows in short runs %.3f'%(m/n),'runs %.3f'%((1+sum(a!=b for a,b in zip(L,L[1:])))/n),flush=True)
    # b: small blocks for either reader by turns, each 65,536 bits or more before the next
    a=stream(9,[lambda w: block(w,bytes(range(256))+b'x'*3)]); b=stream(9,[lambda w: block(w,small)])
    open(F+'turns.bz2','wb').write((a+e*600+b+e*600)*60)
    open(F+'turns-near.bz2','wb').write((a+b)*60+e*600*120)
    open(F+'turns-one.bz2','wb').write((b+e*600+b+e*600)*60)
