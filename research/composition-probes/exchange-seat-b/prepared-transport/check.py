"""Check offset windows, destination-prefix rank bounds and the mixed CRC."""

from itertools import permutations, product
from random import Random

from physical import Tapes
from family import Family, crc, inverse
from ranks import Directory, Query


def groups(p):
    """Emit wavelet nodes in lex order of the remaining low suffix plus a terminator."""
    m=len(p)
    b=(m-1).bit_length()
    by_dest=inverse(p)
    nodes=[]
    for r in range(b):
        buckets=[bytearray() for _ in range(1<<r)]
        for src in by_dest:
            buckets[src % (1<<r)].append((src>>r)&1)
        for a,bits in enumerate(buckets):
            key=tuple((a>>k)&1 for k in reversed(range(r)))+(2,)
            nodes.append((key,r,a,bits))
    return sorted(nodes)


def prepared(m, factor, p, vectors, reverse=False):
    stream=groups(p)
    if reverse:
        stream.reverse()
    directory=Directory(m,factor)
    for _,r,a,bits in stream:
        directory.absorb(r,a,iter(bits))
    sizes=[]
    for vec in vectors:
        query=Query(directory,vec)
        for _,r,a,bits in stream:
            query.absorb(r,a,iter(bits))
        assert list(query.values())==[vec[p[i]] for i in range(m)]
        sizes.append(query.masks.size)
    return directory.table.size,sizes


def small():
    tests=0
    m=4
    vectors=list(product(range(2),repeat=m))
    for p in permutations(range(m)):
        for f in (1,4):
            prepared(m,f,p,vectors,reverse=f==4)
            tests+=len(vectors)
    rng=Random(1443)
    for m in (8,16,32,64):
        for f in (1,3,8):
            p=rng.sample(range(m),m)
            vectors=[[int(i<k) for i in range(m)] for k in range(m+1)]
            vectors.append([rng.randrange(1<<32) for _ in range(m)])
            prepared(m,f,p,vectors,reverse=f==3)
            tests+=len(vectors)
    print(f'fresh vectors matched dense pull on {tests} small cases')


def scales():
    rng=Random(312)
    for m in (512,4096):
        perm=rng.sample(range(m),m)
        boundary=m//2
        fresh=[int(i<boundary) for i in range(m)]
        cuts=sorted(rng.sample(range(1,m),8))
        runs=[sum(i>=k for k in cuts) for i in range(m)]
        for f in (1,4):
            advice,windows=prepared(m,f,perm,[fresh,runs])
            print(f'm={m}, F={f}, directory bits={advice}, '
                  f'half-vector saved mask bits={windows[0]}, '
                  f'eight boundaries={windows[1]}, all mask bits={m*(m-1).bit_length()}')


def private_maps(ps,who=None):
    d={}
    for i,p in enumerate(ps):
        if who is None or who==('B' if i%2 else 'A'):
            d['f',i]=p
            d['b',i]=inverse(p)
    return d


def physical(m,whole=False):
    rng=Random(502+m)
    f=Family(m,2)
    if whole:
        worlds=product(permutations(range(m)),repeat=5)
        queries=list(product(range(1<<m), repeat=2))
    else:
        worlds=[[tuple(rng.sample(range(m),m)) for _ in range(5)] for _ in range(2)]
        def sparse(k):
            return sum(1<<i for i in rng.sample(range(m),k))
        queries=[(sparse(1),sparse(2)),(sparse(3),sparse(min(5,m)))]
    trials=0
    peak=0
    for ps in worlds:
        a=f.owned('A',private_maps(ps,'A'),{})
        maps=private_maps(ps)
        for v,u in queries:
            b=f.owned('B',private_maps(ps,'B'),{'v':v,'u':u})
            both, left, right, neither = [
                crc(f.spelling(maps,{'v':vx,'u':ux}))
                for vx,ux in ((v,u),(v,0),(0,u),(0,0))
            ]
            xs=bytes([1])*len(a)
            tapes=Tapes(f,lambda:(iter(xs),iter(a+b)))
            mixed,change,advice,saved=tapes.mixed()
            assert mixed == both ^ left ^ right ^ neither
            assert change == both ^ right and tapes.passes==3
            peak=max(peak,saved)
            trials+=1
    print(f'five-permutation physical mixed and left-mask change, m={m}, n={f.n}, cases={trials}, passes=3, '
          f'directory bits={advice}, max saved masks in any owner sweep={peak}')


if __name__=='__main__':
    small()
    scales()
    physical(2,True)
    physical(8)
    physical(32)
    physical(128)
