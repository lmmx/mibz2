import random,bz2,sys
# phrases repeated, level 1 blocks (100k): long contexts -> long BWT runs
def make(seed,blocks,phr=60,plen=300,mut=0.004):
    r=random.Random(seed); ab=bytes(range(97,123))+b' \n"{}:,0123456789'
    P=[bytes(r.choice(ab) for _ in range(plen)) for _ in range(phr)]
    out=bytearray()
    while len(out)<99900*blocks-900:
        p=bytearray(r.choice(P))
        for i in range(len(p)):
            if r.random()<mut: p[i]=r.choice(ab)
        out+=p
    return bytes(out)
for name,b in (("one",1),("three",3)):
    d=make(5,b); z=bz2.compress(d,1); open(name+".bz2","wb").write(z); open(name+".raw","wb").write(d); print(name,len(d),len(z))
