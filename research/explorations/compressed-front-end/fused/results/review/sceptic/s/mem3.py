import sys; sys.path.insert(0,__file__.rsplit('/',1)[0])
from gen import *
import subprocess
F='/home/user/mibz2/target/cfe-fused/review/sceptic/f/'
def nr(r,k,al):
    o=[]
    while len(o)<k:
        x=r.randrange(al)+3
        if not o or x!=o[-1]: o.append(x)
    return bytes(o)
def phrases(rows,q,l,tail,seed,al=60):
    r=random.Random(seed); P=[nr(r,l,al)+b'\x01' for _ in range(q)]; o=bytearray()
    while len(o)<rows-tail-1: o+=P[r.randrange(q)]
    return bytes(o[:rows-tail-1])+b'\x02'+nr(r,tail,al)
e=EMPTY(); small=b'the quick brown fox jumps over'
def run(f):
    return [int(subprocess.run(['/home/user/mibz2/target/cfe-fused/memory/bin/peaks-'+b,'1','1',f],capture_output=True,text=True).stdout.split()[1]) for b in ('stock','final')]
if __name__=='__main__':
  for q,l,tail in [(2,60,4000),(3,60,5000),(2,30,3000),(4,150,8000),(2,200,9000),(1,200,12900)]:
    d=phrases(824_310,q,l,tail,1); r=rle1(d); assert len(r)==824310; L,_=bwt(r); rec=1+sum(a!=b for a,b in zip(L,L[1:])); sy=len(mtf(L)[1])
    A=stream(9,[lambda w: block(w,d,18002)])
    for level,cl2 in [(3,1000)]:
      p=F+'p-%d-%d-%d-%d.bz2'%(q,l,tail,level); open(p,'wb').write(A+e*8300+stream(level,[lambda w: block(w,small,cl2)])+e*700)
      a,b=run(p); print(q,l,tail,'rec',rec,'sym',sy,'level',level,a,b,'%+.2f%%'%(100*b/a-100),flush=True)
