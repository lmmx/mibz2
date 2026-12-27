import bz2, random, os
import numpy as np
D="/home/user/mibz2/target/cfe-one/readers/memory/in/"
r=np.random.default_rng(3)
def rnd(n,k): return r.integers(0,k,n,dtype=np.uint8).tobytes()
def save(n,d): open(D+n+".bz2","wb").write(d); print(n,len(d))
for k in (255,200,100,30,4):
    save(f"plain-rnd{k}-1block-9", bz2.compress(rnd(899_900,k),9))
tiny=bytes(range(256))
save("plain-dense+tiny256-9", bz2.compress(rnd(899_981,255)[:899_981]+tiny*3,9))
save("plain-tinystream256+dense-9", bz2.compress(tiny,9)+bz2.compress(rnd(899_900,255),9))
for l in (1,3,5,7,8): save(f"plain-rnd255-1block-{l}", bz2.compress(rnd(l*100_000-100,255),l))
