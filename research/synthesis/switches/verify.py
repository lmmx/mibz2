"""A constant-rate family for the strict three-height checksum."""
from itertools import product
from random import Random

P = (5, 1, 2, 0, 3, 4)
Q = (1, 0, 3, 2, 4, 5)
R = (3, 2, 0, 4, 5, 1)


def code(a):
    return bytes([1+a//3, 3, 3, 3, 1, 1+a%3])


def powers(a, b):
    s = [{i} for i in range(6)]
    for k in range(1, 37):
        s = [{p[j] for p in (a,b) for j in z} for z in s]
        if all(len(t) == 6 for t in s):
            return k
    raise AssertionError


def crc_byte(s, c):
    s ^= c << 24
    for _ in range(8):
        s = (s << 1) ^ (0x104c11db7 if s >> 31 else 0)
    return s


def crc(v):
    s = 0xffffffff
    for b in v:
        s = crc_byte(s, b)
    return s ^ 0xffffffff


def rank(values):
    piv = {}
    for x in values:
        while x:
            p = x.bit_length()
            if p not in piv:
                piv[p] = x
                break
            x ^= piv[p]
    return len(piv)


def cycles(p):
    n = len(p)
    c = [-1]*n
    t = 0
    for i in range(n):
        if c[i] >= 0:
            continue
        x = i
        while c[x] < 0:
            c[x] = t
            x = p[x]
        assert x == i
        t += 1
    return c, t


def join(p, switches):
    """In-place merge of the cycles of p using exchangeable images."""
    root, count = cycles(p)
    par = list(range(count))
    def find(x):
        while x != par[x]:
            par[x] = par[par[x]]
            x = par[x]
        return x
    changes = []
    for j, (a,b) in enumerate(switches):
        c, d = find(root[a]), find(root[b])
        if c == d:
            continue
        p[a], p[b] = p[b], p[a]
        par[c] = d
        changes.append(j)
    assert len(changes) == count-1 and cycles(p)[1] == 1
    return changes


def flip(p, switches, bits):
    z = p[:]
    for (a,b), h in zip(switches,bits,strict=True):
        if h:
            z[a], z[b] = z[b], z[a]
    return z


def binary(h):
    first = bytes(q > 1 for q in h)
    rest = bytes(q > 2 for q in h if q != 1)+bytes(h.count(3))
    return bytes([1])*len(h),first,rest


def dense(h):
    last = b''.join(binary(h))
    p = [i for a in (0,1) for i,c in enumerate(last) if c == a]
    assert cycles(p)[1] == 1
    z = len(h)
    a = [0]*z
    for i in range(z):
        j, t = p[i], 0
        while j >= z:
            j, t = p[j], t+1
        a[j] = t
    assert bytes(a) == h


class Layout:
    def __init__(self,k):
        assert k >= 2
        self.k = k
        self.t = t = 6**(k-1)
        self.n = n = 6*t
        self.m = m = t//6
        self.products = [3*t+6*i for i in range(m)]
        self.x = [v%t*6+P[v//t] for v in range(n)]
        self.y = [j*n+v%t*6+q[v//t] for j,q in enumerate((Q,R)) for v in range(n)]
        self.jx = join(self.x,[(v,v+3*t) for v in range(3*t)])
        self.jy = join(self.y,[(v,n+v) for v in range(n)])
        self.sx = [(v-3*t,v) for v in self.products]
        self.sy = [(v,n+v) for v in self.products]
        # Vertex 1 is never a switch. Exchange two outputs here to splice.
        self.keys = []
        digits = b''.join(code(a) for a in range(6))
        for a in range(6):
            assert digits.find(code(a)) == 6*a
        words = [b''.join(map(code,u)) for u in product(range(6),repeat=k)]
        self.words = words
        # Number the rotation classes. A code start has 3 rows per
        # context. A fixed inner suffix has 6 following logical digits.
        keys = [(w,v,0) for v,w in enumerate(words)]
        for h in range(3):
            for u in range(t):
                for r in range(1,6):
                    keys.append((code(h)[r:]+words[u][6:],h*t+u,r))
        keys.sort()
        # Lexical sort of those keys alone may have a prefix collision
        # across offsets for short k. In this construction the marker
        # in the first two words fixes the offset.
        assert all(not w[0].startswith(v[0]) for v,w in zip(keys,keys[1:]))
        self.keys = keys
        pos = {}
        i = 0
        for _,v,r in keys:
            if r:
                i += 6
            else:
                pos[v] = i
                i += 3
        assert i == 18*n
        self.at = [pos[v] for v in self.products]
        assert all(b == a+18 for a,b in zip(self.at,self.at[1:]))
        self.coeff = [0]*m
        f = crc([1,0,1])^crc([0,0,0])
        j = i-3
        for a in reversed(range(m)):
            while j > self.at[a]:
                j -= 1
                f = crc_byte(f,0)
            self.coeff[a] = f

    def variants(self,side,rng):
        p,s = (self.x,self.sx) if side == 'x' else (self.y,self.sy)
        yield (0,)*self.m, p
        trials = [tuple(rng.randrange(2) for _ in s) for _ in range(4)]
        if self.m <= 6:
            trials = product((0,1),repeat=self.m)
        for z in trials:
            q = flip(p,s,z)
            bits = list(z)
            for j in join(q,s):
                bits[j] ^= 1
            assert flip(p,s,bits) == q
            yield tuple(bits),q

    def combine(self,px,py,brute=False):
        n,t = self.n,self.t
        z = px+[v+n for v in py]
        z[1],z[n+1] = z[n+1],z[1]
        pred = [0]*(3*n)
        for i,j in enumerate(z):
            pred[j] = i
        # Even for invalid settings these keys give the sorted rows
        # of the disjoint cycles. Only use valid sides for the lower bound.
        h = bytearray()
        for _,v,r in self.keys:
            if r == 0:
                pairs = sorted((z[x]%6,1+(pred[x]%n//t)%3) for x in (v,n+v,2*n+v))
                assert pairs[0][0]<pairs[1][0]<pairs[2][0]
                h.extend(a for _,a in pairs)
            elif r == 1:
                b = [0]*6
                for j in (v,v+3*t):
                    for x in (j,n+j,2*n+j):
                        assert b[z[x]%6] == 0
                        b[z[x]%6] = 1+j//(3*t)
                h.extend(b)
            else:
                h.extend([code(v//t)[r-1]]*6)
        if brute:
            assert cycles(z)[1] == 1
            i = 0
            text = bytearray()
            for _ in z:
                text.extend(code(i%n//t))
                i = z[i]
            # Independent cyclic rotations, with doubling to avoid
            # storing a quadratic number of bytes.
            a = list(text)
            length = len(text)
            step = 1
            while len(set(a)) < length and step < length:
                w = list(zip(a,a[step:]+a[:step]))
                num = {s:j for j,s in enumerate(sorted(set(w)))}
                a = [num[s] for s in w]
                step *= 2
            assert len(set(a)) == length
            gold = bytes(text[j-1] for j in sorted(range(length),key=a.__getitem__))
            assert h == gold
            dense(h)
        _,first,rest = binary(h)
        return first, rest, crc(a>b for a,b in zip(h,sorted(h)))


def test(k,rng):
    d = Layout(k)
    m = d.m
    # Check factorisation on all settings at small sizes, even those
    # that yield multiple cycles.
    def examine(xp,yp,brute):
        f,r,c = {},{},{}
        for (x,px),(y,py) in product(xp.items(),yp.items()):
            a,b,z = d.combine(px,py,brute)
            assert a == f.setdefault(x,a)
            assert b == r.setdefault(y,b)
            c[x,y] = z
        u = (0,)*m
        for (x,y),v in c.items():
            w = v^c[u,y]^c[x,u]^c[u,u]
            for p,q,t in zip(x,y,d.coeff):
                if p and q:
                    w ^= t
            assert not w
        return len(c)
    raw = 0
    if k <= 3:
        bits = list(product((0,1),repeat=m))
        raw = examine({x:flip(d.x,d.sx,x) for x in bits},
                      {y:flip(d.y,d.sy,y) for y in bits},False)
    xp = dict(d.variants('x',rng))
    yp = dict(d.variants('y',rng))
    full = examine(xp,yp,True)
    print(f'k={k} N={d.n} m={m} joins=({len(d.jx)},{len(d.jy)}) '
          f'raw={raw} primitive_grid={len(xp)}x{len(yp)}={full} '
          f'min_bit={min(sum((v>>i)&1 for v in d.coeff) for i in range(32))}',flush=True)


if __name__ == '__main__':
    print('matrix powers', powers(P,P[3:]+P[:3]),powers(Q,R))
    assert all(len({p[a] for a in (h,h+3) for p in (P,Q,R)}) == 6 for h in range(3))
    delta = [crc((1,0,1))^crc((0,0,0))]
    for _ in range(31):
        x = delta[-1]
        for _ in range(18):
            x = crc_byte(x,0)
        delta.append(x)
    print('mixed',hex(delta[0]),'rank',rank(delta))
    assert rank(delta) == 32
    rng = Random(129710)
    for k in (2,3,4,5):
        test(k,rng)
