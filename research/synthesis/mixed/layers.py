"""Physical test of the many-choice ordinary checksum construction."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"ordinary"))
from named import crc, crc_byte, rank, raw, shift, binary, change, power, N, small_inverse
import random
from itertools import product, permutations


def pairs(z,b,lo):
    return bytes(v for i in reversed(range(b)) for v in
                 (lo+((z>>i)&1), lo+1-((z>>i)&1)))


def inverse(p):
    q = [0]*len(p)
    for i,x in enumerate(p):
        q[x] = i
    return q


def sorted_bwt(text):
    # Direct order by doubling, independent of how names were made.
    n = len(text)
    a = list(text)
    k = 1
    while k<n and len(set(a))<n:
        w = list(zip(a,a[k:]+a[:k]))
        r = {t:j for j,t in enumerate(sorted(set(w)))}
        a = [r[t] for t in w]
        k *= 2
    assert len(set(a))==n and min(a)==a[0]
    return bytes(text[x-1] for x in sorted(range(n),key=a.__getitem__))


class Layout:
    def __init__(self,m,passes=2):
        assert m>1 and m&(m-1)==0 and passes>0
        self.m = m
        self.t = 2*passes-1
        self.l = l = 2*self.t-1
        self.s = s = 2*l+5
        self.center = l+2
        self.g = g = (s-1).bit_length()
        self.b = b = (m-1).bit_length()
        self.owners = [2]+[1+i%2 for i in range(l)]+[2,2]+[1+i%2 for i in reversed(range(l))]+[2,1]
        self.pad = 0
        self.prefix = [bytes([1]*5+[2])+pairs(j,g,1) for j in range(s)]
        self.tag = [pairs(j,g,1)+bytes([2]) for j in range(s)]
        # In the finite screens below no padding is needed. For a
        # very large t make the correction only in the first layer's
        # fixed name prefix, keeping a uniform physical length by
        # choosing a fixed 2 or 3 for that one symbol.
        self.adjust = [2]*s
        lens = [len(raw(self.name(j,0,1))) for j in range(s)]
        if sum(lens)%65537 == 0:
            self.adjust[0] = 3
            lens[0] += 1
        self.d = d = sum(lens)
        self.n = n = 3*m*d
        self.ell = len(self.name(0,0,1))
        assert d%65537
        self.names = {(j,i,a):self.name(j,i,a) for j in range(s)
                      for i in range(m) for a in (1,2,3)}
        assert all(len(w)==self.ell and len(raw(w))==lens[j]
                   for (j,i,a),w in self.names.items())
        c = self.center
        delta = crc(raw(self.names[c,0,2])) ^ crc(raw(self.names[c,0,3]))
        assert delta
        self.delta = delta
        h = delta ^ shift(delta,m*d)
        assert h
        self.effects = [shift(h,n-i*d-sum(lens[:c+1])-m*d) for i in range(m)]
        for start in range(0,m-31,32):
            assert rank(self.effects[start:start+32]) == 32

    def name(self,j,i,a):
        h = self.owners[j]
        return (self.prefix[j]+bytes([self.adjust[j]])+pairs(i,self.b,h)
                +pairs(a-1,2,h)+self.tag[j])

    def walk(self,ps,v,u):
        texts = bytearray()
        back = [inverse(t) for t in reversed(ps)]
        z = len(ps)
        assert z==self.l
        for b in (1,2,3):
            for a in range(self.m):
                i,j = a,b
                texts.extend(self.names[0,i,j])
                j = change(j,1,v[i])
                for r,q in enumerate(ps):
                    texts.extend(self.names[1+r,i,j])
                    i = q[i]
                texts.extend(self.names[z+1,i,j])
                j = change(j,2,u[i])
                texts.extend(self.names[z+2,i,j])
                j = change(j,2,u[i])
                for r,q in enumerate(back):
                    texts.extend(self.names[z+3+r,i,j])
                    i = q[i]
                texts.extend(self.names[2*z+3,i,j])
                j = change(j,1,v[i])
                texts.extend(self.names[2*z+4,i,j])
                assert (i,j)==(a,b)
        return bytes(texts)

    def world(self,ps,v,u,deep):
        text = self.walk(ps,v,u)
        t = self.ell
        # Keys (suffix, next full name) exist for every interior
        # rotation. Starts are unique by the current name alone.
        ext = text+text[:t]
        pos = sorted(range(len(text)),key=lambda i:ext[i:i+t-(i%t)+(t if i%t else 0)])
        assert pos[0]==0
        h = bytes(text[x-1] for x in pos)
        tape = raw(text)
        assert len(tape)==self.n
        if deep:
            assert h == sorted_bwt(text)
            assert tape == small_inverse(h)
        _,x,y = binary(h)
        return x,y,crc(tape)

    def interaction(self,ps,v,u):
        s = 0
        for i,f in enumerate(v):
            k = i
            for q in ps:
                k = q[k]
            if f and u[k]:
                s ^= self.effects[i]
        return s


def test(m,passes,rng):
    a = Layout(m,passes)
    z = (0,)*m
    zero = tuple(range(m))
    def perm():
        return tuple(rng.sample(range(m),m))
    def vector():
        return tuple(rng.randrange(2) for _ in range(m))
    if m==2:
        ps=list(permutations(range(m)))
        xs=list(product(ps,repeat=a.t))
        ys=list(product(ps,repeat=a.t-1))
        bits=list(product((0,1),repeat=m))
        pairs=list(product(bits,repeat=2))
    else:
        count = 1 if m>16 else 2
        xs=[(zero,)*a.t]+[tuple(perm() for _ in range(a.t)) for _ in range(count)]
        ys=[(zero,)*(a.t-1)]+[tuple(perm() for _ in range(a.t-1)) for _ in range(count)]
        queries=[(vector(),vector()) for _ in range(count)]
        pairs=list({(v,u) for p,q in queries for v in (z,p) for u in (z,q)})
    left,right = {},{}
    total=deep=0
    for x,y in product(xs,ys):
        p = [x[i//2] if not i%2 else y[i//2] for i in range(a.l)]
        crc_table={}
        for v,u in pairs:
            check = m<=8 or (v==z and u==z)
            l,r,h = a.world(p,v,u,check)
            assert left.setdefault(x,l)==l
            assert right.setdefault((y,v,u),r)==r
            crc_table[v,u]=h
            total+=1
            deep+=check
        for v,u in pairs:
            got=crc_table[v,u]^crc_table[v,z]^crc_table[z,u]^crc_table[z,z]
            assert got==a.interaction(p,v,u), (hex(got),hex(a.interaction(p,v,u)))
    print(passes,m,a.s,a.ell,a.d,a.n,total,deep,hex(a.delta),rank(a.effects),
          min(sum(1 for v in a.effects if (v>>i)&1) for i in range(32)),flush=True)


if __name__=='__main__':
    assert power(2,N)==1 and all(power(2,N//q)!=1 for q in (3,5,17,257,65537))
    rng=random.Random(164736)
    print('passes m layers physical stride n assignments dense delta rank minbit')
    for m,p in [(2,1),(2,2),(4,2),(8,3),(32,2),(64,2),(128,2)]:
        test(m,p,rng)
