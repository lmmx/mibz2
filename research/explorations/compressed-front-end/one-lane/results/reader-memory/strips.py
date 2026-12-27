"""plain bzip2 output, two files joined: a level 9 block that only the record route takes, so that the queues' buffer is long and no list of strips is made; then a level L block
that the shipped rank front declines from its bitmaps (literals over 16% of the level)"""
import bz2, random, sys
D="/home/user/mibz2/target/cfe-one/readers/memory/in/"
R=random.Random(4)
def giant(n,k):   # long repeats, k places changed
    d=bytearray(b"ab"*(n//2))
    for i in R.sample(range(n),k): d[i]=R.randrange(97,123)
    return bytes(d)
for k in (2000,4000,6000,9000,14000):
    a=giant(899_000,k); 
    for L,m in ((3,60_000),(2,40_000),(1,20_000)):
        b=giant(L*100_000-1000-m,1000)+bytes(R.randrange(97,117) for _ in range(m))
        open(D+f"strips-{k}-{L}.bz2","wb").write(bz2.compress(a,9)+bz2.compress(b,L))
        open(D+f"strips-b-{L}.bz2","wb").write(bz2.compress(b,L))
    open(D+f"strips-a-{k}.bz2","wb").write(bz2.compress(a,9))
