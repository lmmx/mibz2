"""Ordinary binary CRC on the named compensated switches."""
from itertools import product
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"switches"))
from verify import crc, crc_byte, rank, binary, cycles

N = (1 << 32)-1


def mul(a,b):
    c = 0
    while b:
        if b&1:
            c ^= a
        b >>= 1
        a = (a<<1) ^ (0x104c11db7 if a>>31 else 0)
    return c


def power(a,b):
    c = 1
    while b:
        if b&1:
            c = mul(c,a)
        a = mul(a,a)
        b >>= 1
    return c


def shift(v,n):
    return mul(v,power(256,n))


def raw(h):
    return b''.join(bytes([0])+bytes([1])*a for a in h)


def small_inverse(h):
    last = b''.join(binary(h))
    p = [i for b in (0,1) for i,x in enumerate(last) if x == b]
    assert cycles(p)[1] == 1
    x = 0
    out = bytearray()
    for _ in p:
        out.append(int(x >= len(h)))
        x = p[x]
    return out


def change(j,lo,z):
    return 2*lo+1-j if z and j in (lo,lo+1) else j


def digit(j,t):
    return bytes([j,4-j,4-t,t])


def route(v,j,x,y):
    i,r = divmod(v,3)
    if r != 1:
        j = change(j,2,y[i])
    if r != 2:
        j = change(j,1,x[i])
    return j


class Named:
    def __init__(self,m):
        self.m = m
        assert m>1 and m&(m-1) == 0
        n = 3*m
        b = (n-1).bit_length()
        pad = int((39+5*b)%65537 == 0)
        self.L = 39+5*b+2*pad
        names = []
        for v in range(n):
            bits = [(v>>j)&1 for j in reversed(range(b))]
            names.append(bytes([2]+5*[3]+[1]+[a for q in bits for a in (1+q,2-q)]
                               +[1]*(1+pad)))
        self.edge = {}
        table = []
        for v in range(n):
            for j in (1,2,3):
                t = j if v+1<n else j%3+1
                block = names[v]+digit(j,t)
                assert len(raw(block)) == self.L
                self.edge[v,j] = block
                for r in range(len(block)):
                    key = block[r:]+names[(v+1)%n]
                    table.append((key,v,j,r))
        table.sort()
        assert all(not a[0].startswith(b[0]) for b,a in zip(table,table[1:]))
        self.rows = [(v,j,r) for _,v,j,r in table]
        v,j,r = self.rows[0]
        self.kill = v//3
        self.origin = ((j-1)*n+v)*self.L+len(raw(self.edge[v,j][:r]))
        t = crc(raw(digit(1,1))) ^ crc(raw(digit(2,2)))
        self.coeff = []
        for i in range(m):
            if i == self.kill:
                self.coeff.append(0)
                continue
            h = 0
            for lane in (1,2):
                at = ((lane*n+3*i)*self.L-self.origin)%(3*n*self.L)
                assert at+self.L <= 3*n*self.L
                h ^= shift(t,3*n*self.L-at-self.L)
            self.coeff.append(h)

    def world(self,x,y):
        assert x[self.kill] == y[self.kill] == 0
        h = bytearray()
        src = {}
        trail = bytearray()
        n = 3*self.m
        for lane in (1,2,3):
            j = lane
            for v in range(n):
                p = route(v,j,x,y)
                src[v,p] = j
                trail.extend(self.edge[v,p])
                j = p
            assert j == lane
        for v,p,r in self.rows:
            h.append(self.edge[v,p][r-1] if r else src[v,p])
        off = self.origin
        out = raw(trail)
        out = out[off:]+out[:off]
        assert out == small_inverse(h)
        _,left,right = binary(h)
        return left, right, crc(out)


def test(m):
    a = Named(m)
    z = (0,)*m
    if m<=4:
        sets = [x for x in product((0,1),repeat=m) if not x[a.kill]]
    else:
        from random import Random
        g = Random(m)
        sets = [z]+[tuple(g.randrange(2) if i!=a.kill else 0 for i in range(m))
                    for _ in range(3)]
    f,r,c = {},{},{}
    for x,y in product(sets,repeat=2):
        u,v,h = a.world(x,y)
        assert f.setdefault(x,u) == u and r.setdefault(y,v) == v
        c[x,y] = h
    for (x,y),w in c.items():
        h = w^c[x,z]^c[z,y]^c[z,z]
        for j,d in enumerate(a.coeff):
            if x[j] and y[j]:
                h ^= d
        assert not h
    assert sum(bool(q) for q in a.coeff)==m-1
    print(m,a.L,a.kill,len(c),len(u)+len(v)+len(u),rank(a.coeff),
          min(sum((q>>j)&1 for q in a.coeff) for j in range(32)),flush=True)


if __name__=='__main__':
    assert power(2,N) == 1
    for q in (3,5,17,257,65537):
        assert power(2,N//q)!=1
    print('unit order',N,'delta',hex(crc(raw(digit(1,1)))^crc(raw(digit(2,2)))))
    print('m L fixed pairs binary rank minbit')
    for m in (2,4,16,64,256): test(m)
