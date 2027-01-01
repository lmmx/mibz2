import bz2,random
def w(n,lo,hi,seed):
    r=random.Random(seed);o=bytearray()
    while len(o)<12_000_000: o+=bytes([r.randrange(256)])*r.randint(lo,hi)
    open(f'/tmp/w/c/{n}.bz2','wb').write(bz2.compress(bytes(o),9));print(n,len(o))
for i,(lo,hi) in enumerate([(40,64),(50,76),(52,62),(60,76),(64,72),(1,130),(72,90)]): w(f'b{lo}_{hi}',lo,hi,20+i)
