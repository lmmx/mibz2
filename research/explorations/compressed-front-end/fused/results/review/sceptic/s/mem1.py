import sys; sys.path.insert(0,__file__.rsplit('/',1)[0])
from gen import *
F='/home/user/mibz2/target/cfe-fused/review/sceptic/f/'
def a(rows,u,claim): 
    d=periodic(rows,u,1)
    return stream(9,[lambda w: block(w,d,claim)])
e=EMPTY()
small=b'the quick brown fox jumps over'
def l3(level,claim,pad=0): return stream(level,[lambda w: block(w,small,claim,pad)])
for name,u,claim,level in [('u2000-3',2000,18002,3),('u2000-2',2000,18002,2),('u2000-1',2000,18002,1),('u2000-4',2000,18002,4),('u2000-noclaim',2000,None,3)]:
    A=a(824_310,u,claim)
    open(F+'m-'+name+'.bz2','wb').write(A+e*8300+l3(level,100_000*level//25//50+1 if level<4 else 1000)+e*700)
print(len(A))
