from mem4 import *
import random,bz2
r=random.Random(5)
all_=stream(9,[lambda w: block(w,bytes(range(256))*2)])
d=phrases(300_000,3,60,5000,1)
# the block behind it has 900,000 bits behind its header
b=stream(9,[lambda w: block(w,d,18002)])
z=all_+b+e*8300; open(F+'handoff.bz2','wb').write(z); assert bz2.decompress(z)==bytes(range(256))*2+d
z=all_+stream(9,[lambda w: block(w,d,18001)])+e*8300; open(F+'handoff-18001.bz2','wb').write(z)
