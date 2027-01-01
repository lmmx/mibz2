import bz2,random,sys
r=random.Random(7)
def w(n,d): open(f'/tmp/w/c/{n}.bz2','wb').write(bz2.compress(bytes(d),9)); print(n,len(d))
def runs(total,lo,hi,alpha=256):
    o=bytearray()
    while len(o)<total: o+=bytes([r.randrange(alpha)])*r.randint(lo,hi)
    return o
w('runs4k',runs(10_000_000,1,4096))     # random-length runs
w('runs300',runs(12_000_000,1,600))
w('short12',runs(8_000_000,11,22))       # just past the size rule: many short runs
w('short40',runs(12_000_000,20,60))
