from mem4 import *
import bz2
open(F+'pads-exact.bz2','wb').write(b''.join(stream(9,[lambda w,i=i: block(w,small,None,400_000)]) for i in range(40)))
r=random.Random(1); txt=bz2.decompress(open('/home/user/mibz2/target/cfe-fused/mem/jb/in/text-1.bz2','rb').read()); print(len(txt))
def bin_(n): return bytes(r.getrandbits(8) for _ in range(n))+bytes(range(256))
z=b'';n=0
for i in range(60):
    a=bin_(9000); t=txt[i*9000%(len(txt)-60000):][:40000]; n+=len(a)+len(t); x,y=bz2.compress(a,9),bz2.compress(t,9); z+=x+y
print(len(x)*8,len(y)*8,len(z),n); open(F+'cat-small.bz2','wb').write(z)
