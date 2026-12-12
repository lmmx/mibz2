"""Transport of a public binary vector on the actual paired wavelet orders."""

import sys
from pathlib import Path
from itertools import permutations, product
from collections import defaultdict
from random import Random

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/'mixed'))
from layers import Layout, pairs, inverse, binary


def dummy(p, t):
    """Enumerate by the same free pattern in each key. Low bits first."""
    options = []
    for x in range(1 << p):
        wins = [j+2 for j in range(0, p-2, 3) if (x >> j) & 3 == 3]
        if len(wins) >= t and not any((x >> j) & 1 for j in wins[:t]):
            options.append((x,wins[:t]))
    h = 1 << (len(options).bit_length()-1)
    return [x+sum(((k>>u)&1)<<j for u,j in enumerate(w))
            for k in range(1<<t) for x,w in options[:h]]


class Routing:
    def __init__(self,p,t,plain=False):
        self.p, self.t = p, t
        code = dummy(p,t)
        self.K = 1 << t
        self.S = s = len(code)
        self.h = s//self.K
        self.m = m = 16<<p
        assert len(set(code))==s and s<=m//32
        self.starts = [[m*a//2+3*m//8+4*i+3 for i in range(s)] for a in (0,1)]
        self.target = [8*i+3 for i in range(s)]
        self.pad = [m//2+8*c+7 for c in (range(s) if plain else code)]
        # Fixed unselected pairs. Keep low 11 away from both moving intervals.
        left = set(range(m)).difference(*self.starts)
        right = set(range(m)).difference(self.target,self.pad)
        self.fixed = [None]*m
        def match(keys,values):
            assert len(keys)<=len(values)
            for x,y in zip(keys,values):
                left.remove(x)
                right.remove(y)
                self.fixed[x]=y
        match(sorted(x for x in left if x%4==3),
              sorted(y for y in right if y%4!=3 and y>=m//2))
        match(sorted(x for x in left if x%4!=3 and x<3*m//8),
              []) if False else None
        guarded = sorted(y for y in right if y%4==3)
        match(sorted(x for x in left if x%4!=3 and x<3*m//8)[:len(guarded)],guarded)
        assert all(y%4!=3 for y in right)
        match(sorted(left),sorted(right))
        assert not left and not right

    def index(self,bank):
        assert len(bank)==self.h
        return [self.h*bank[i%self.h][i//self.h]+i%self.h for i in range(self.S)]

    def route(self,P,k):
        out = self.fixed.copy()
        for i,j in enumerate(P):
            a = int(i>=k*self.h)
            out[self.starts[a][i]]=self.target[j]
            out[self.starts[1-a][i]]=self.pad[i]
        assert sorted(out)==list(range(self.m))
        return out

    def check(self,P,k,z):
        # Independent fixed vector on [0,m/2). Positions at active destinations.
        pushed = bytes(int(x<self.m//2) for x in inverse(z))
        assert all(pushed[y]==int(i<k*self.h)
                   for y,i in zip(self.target,inverse(P),strict=True))


def split(z):
    """Single uncomplemented copy of each varying-index group in both directions."""
    m=len(z)
    early,late=bytearray(),bytearray()
    for q in [inverse(z),z]:
        for l in range((m-1).bit_length()):
            bucket=[bytearray() for _ in range(1<<l)]
            for j in q:
                bucket[j%len(bucket)].append((j>>l)&1)
            for r,a in enumerate(bucket):
                (late if l>=2 and r>>(l-2)==3 else early).extend(a)
    return bytes(early),bytes(late)


def actual(a,z,owner):
    """Sort every rotation by actual remaining name, then next name. No level formula."""
    k=0 if owner==1 else 1
    ps=[range(a.m)]*5
    ps[k]=z
    mask=bytes(a.m)
    text=a.walk(ps,mask,mask)
    t=a.ell
    ext=text+text[:t]
    edge=pairs(3,2,owner)
    key=lambda i:ext[i:i+t-(i%t)+(t if i%t else 0)]
    pos=sorted(range(len(text)),key=key)
    assert pos[0]==0
    h=bytes(text[x-1] for x in pos)
    b=sum(key(x)<edge for x in pos)
    _,first,second=binary(h)
    if owner==1:
        halves=first[:b],first[b:]
    else:
        cut=sum(v>=2 for v in h[:b])
        halves=second[:cut],second[cut:]
    assert len(first)==len(h)
    return halves


def check_full(p,t):
    m=16<<p
    a=Layout(m)
    for who in (1,2):
        for plain in (False,True):
            g=Routing(p,t,plain)
            # Two data permutations in the same late class.
            ids=tuple(range(g.K))
            alt=tuple(reversed(ids))
            outs={}
            for flip,k in product((0,1),range(g.K+1)):
                P=g.index([alt if flip and r%4!=3 else ids for r in range(g.h)])
                z=g.route(P,k)
                g.check(P,k,z)
                outs[flip,k]=actual(a,z,who)
            assert outs[0,0][0]!=outs[1,0][0]
            same=all(outs[flip,0][0]==v[0] for (flip,k),v in outs.items())
            assert same!=plain
            assert all(outs[0,k][1]==v[1] for (flip,k),v in outs.items())
            print('full',who,m,a.ell,a.n,'plain' if plain else 'coded',
                  len(outs),len({v[0] for v in outs.values()}),
                  len({v[1] for v in outs.values()}),int(same),flush=True)


def test(p,t,all_banks):
    g=Routing(p,t)
    s,h,K=g.S,g.h,g.K
    rng=Random(13+t)
    if all_banks:
        banks=product(permutations(range(K)),repeat=h)
    else:
        banks=([rng.sample(range(K),K) for r in range(h)] for _ in range(4))
    classes=defaultdict(int)
    deltas={}
    n=0
    for bank in banks:
        P=g.index(bank)
        seen=None
        late_keys=set()
        for k in range(K+1):
            z=g.route(P,k)
            g.check(P,k,z)
            early,late=split(z)
            if seen is None:
                seen=early
            assert seen==early
            if k==0: base=late
            else:
                change=bytes(x^y for x,y in zip(base,late))
                if n==0: deltas[k]=change
                else: assert deltas[k]==change
            late_keys.add(late)
        assert len(late_keys)==K+1
        classes[base]+=1
        n+=1
    print('index',g.m,p,t,s,h,K,n,n*(K+1),len(classes),max(classes.values()),flush=True)


if __name__=='__main__':
    print('index m p t S h K banks sweeps classes largest')
    for p,t,ex in [(5,1,True),(6,1,True),(8,2,False),(10,2,False),(12,3,False)]:
        test(p,t,ex)
    print('full owner m name n model sweeps early late same_early_for_all_queries')
    check_full(5,1)
