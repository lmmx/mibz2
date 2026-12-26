import random
def make(seed,n,phr=25,plen=400,mut=0.002):
    r=random.Random(seed); ab=bytes(range(97,123))+b' \n"{}:,0123456789'
    P=[bytes(r.choice(ab) for _ in range(plen)) for _ in range(phr)]
    out=bytearray()
    while len(out)<n:
        p=bytearray(r.choice(P))
        for i in range(len(p)):
            if r.random()<mut: p[i]=r.choice(ab)
        out+=p
    return bytes(out[:n])
