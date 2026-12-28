import sys; sys.path.insert(0,__file__.rsplit('/',1)[0])
from gen import *
F='/home/user/mibz2/target/cfe-fused/review/sceptic/f/'
def mix(rows,u,seed,al=8,per=b'abcdefgh'):
    r=random.Random(seed); b=bytes(97+r.randrange(al) for _ in range(u))
    d=b+(per*(rows//len(per)+1)); d=d[:rows]
    x=rle1(d)
    d=d[:rows-(len(x)-rows)]
    return d
e=EMPTY()
small=b'the quick brown fox jumps over'
if __name__=='__main__':
  for name,u,claim,level,cl2 in [('A3',14900,18002,3,1000),('A2',14900,18002,2,900),('A1',14900,18002,1,500),('A3p',14900,18002,3,241),('A3n',14900,None,3,1000)]:
    d=mix(824_310,u,3); r=rle1(d); L,_=bwt(r); print(name,len(d),len(r),'records',1+sum(a!=b for a,b in zip(L,L[1:])),'symbols',len(mtf(L)[1]))
    A=stream(9,[lambda w: block(w,d,claim)])
    open(F+'n-'+name+'.bz2','wb').write(A+e*8300+stream(level,[lambda w: block(w,small,cl2)])+e*700)
