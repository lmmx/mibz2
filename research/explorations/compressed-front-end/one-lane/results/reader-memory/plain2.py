import bz2, random, os
import numpy as np
D="/home/user/mibz2/target/cfe-one/readers/memory/in/"
r=np.random.default_rng(5)
def rnd(n,k): return r.integers(0,k,n,dtype=np.uint8).tobytes()
def save(n,d): open(D+n+".bz2","wb").write(d); print(n,len(d))
for b in (2,3,5,10,20): save(f"plain-rnd255-{b}blocks-9", bz2.compress(rnd(899_981*b,255),9))
