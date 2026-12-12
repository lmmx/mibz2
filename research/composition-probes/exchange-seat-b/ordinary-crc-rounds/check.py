"""Check the collision identities, both locally emitted tapes and the full CRC fold."""

from collections import Counter
from itertools import permutations, product
from random import Random

from family import Family, crc, inverse, mul, power
from audit import binary_oracle
from wavelet import Reader


def push_bits(p,x):
    return sum(((x>>i)&1)<<j for i,j in enumerate(p))


def collision_identities(d):
    rng=Random(100+d)
    perms=list(permutations(range(d)))
    rng.shuffle(perms)
    # Nonuniform weights and correlated matrix pairs, as after conditioning.
    atoms=[(p,tuple(inverse(p))) for r,p in enumerate(perms[:2*d]) for _ in range(1+r%4)]
    transforms={p:[push_bits(p,x) for x in range(1<<d)] for pair in atoms for p in pair}
    joint=signs=0
    for x,y in product(range(1<<d),repeat=2):
        counts=Counter((transforms[p][x],transforms[q][y]) for p,q in atoms)
        joint+=sum(n*n for n in counts.values())
        sign=sum(1-2*((transforms[p][x]&y).bit_count()%2) for p,_ in atoms)
        signs+=sign*sign
    def equal_mask_count(p,q):
        rel=[inverse(q)[j] for j in p]
        seen=set()
        cycles=0
        for i in range(d):
            if i not in seen:
                cycles+=1
                j=i
                while j not in seen:
                    seen.add(j)
                    j=rel[j]
        return 1<<cycles
    joined=central=0
    for (p,q),(r,s) in product(atoms,repeat=2):
        a=equal_mask_count(p,r)
        joined+=a*equal_mask_count(q,s)
        central+=a*(1<<d)
    assert (joint,signs)==(joined,central)
    print(f'd={d}, weighted permutation tuples={len(atoms)}, '
          f'collision numerator={joint}, squared-sign numerator={signs}')


def maps(ps,party=None):
    out={}
    for i,p in enumerate(ps):
        owner='A' if i%2==0 else 'B'
        if party is not None and party!=owner:
            continue
        out['f',i]=p
        out['b',i]=inverse(p)
    return out


def rank(values):
    piv={}
    for a in values:
        while a and a.bit_length() in piv:
            a^=piv[a.bit_length()]
        if a:
            piv[a.bit_length()]=a
    return len(piv)


def grid(m,p,full=False):
    fam=Family(m,p)
    rng=Random(937+m*11+p)
    normal=tuple(range(m))
    if full:
        ps_list=product(permutations(range(m)),repeat=fam.length)
        queries=list(product(range(1<<m),repeat=2))
    else:
        ps_list=[[normal]*fam.length,
                 [tuple(rng.sample(range(m),m)) for _ in range(fam.length)]]
        v,u=rng.getrandbits(m),rng.getrandbits(m)
        queries=list(product((0,v),(0,u)))
    samples=dense=wavelet=0
    alice={}
    bob={}
    for permset in ps_list:
        akey=tuple(permset[::2])
        if akey not in alice:
            alice[akey]=fam.owned('A',maps(permset,'A'),{})
        first=alice[akey]
        xs=bytes([1])*len(first)
        world={}
        for v,u in queries:
            key=tuple(permset[1::2]),v,u
            masks={'v':v,'u':u}
            if key not in bob:
                bob[key]=fam.owned('B',maps(permset,'B'),masks)
            rest=bob[key]
            want=fam.spelling(maps(permset),masks)
            assert len(xs)+len(first)+len(rest)==len(want)==fam.n
            if full or (v and u) or not samples:
                result=binary_oracle(xs+first+rest)
                assert result is not None and result[1]==want
                dense+=1
            expected=crc(want)
            assert fam.folded(permset,v,u)==expected
            if full or (v and u and permset!=[normal]*fam.length):
                scan=Reader(fam,lambda:(iter(xs),iter(first+rest)))
                assert scan.checksum()==expected
                assert scan.passes==1+(2*p-1)*(m-1).bit_length()
                wavelet+=1
            samples+=1
            world[v,u]=expected
        for v,u in queries:
            mixed=world[v,u]^world[0,u]^world[v,0]^world[0,0]
            for i,w in enumerate(fam.w):
                j=i
                for perm in permset:
                    j=perm[j]
                if (v>>i)&(u>>j)&1:
                    mixed^=mul(w,fam.cm)
            assert mixed==0
    effects=[mul(w,fam.cm) for w in fam.w]
    if m>=32:
        for i in range(m-31):
            assert rank(effects[i:i+32])==32
    print(f'p={p}, m={m}, n={fam.n}, cases={samples}, dense={dense}, '
          f'distinct A tapes={len(alice)}, distinct B inputs={len(bob)}, '
          f'CRC coefficient rank={rank(effects)}, physical reader cases={wavelet}, '
          f'physical passes={1+(2*p-1)*(m-1).bit_length()}')


if __name__=='__main__':
    maximum=(1<<32)-1
    assert power(2,maximum)==1
    assert all(power(2,maximum//q)!=1 for q in (3,5,17,257,65537))
    collision_identities(4)
    collision_identities(5)
    grid(2,2,True)
    for m,p in ((8,1),(8,3),(64,2),(128,2)):
        grid(m,p)
