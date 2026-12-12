"""Independent owned-stream construction and a full-checksum communication protocol."""

from array import array
from collections import defaultdict
from functools import reduce
from operator import xor
from pathlib import Path
import sys

sys.path.insert(0,str(Path(__file__).resolve().parent.parent / 'strict-crc-circuits'))
from reader import MASK, crc


def mul(a,b):
    r = 0
    while b:
        if b&1:
            r ^= a
        a = (a<<1) ^ (0x104c11db7 if a>>31 else 0)
        b >>= 1
    return r


def power(base,n):
    res = 1
    while n:
        if n&1:
            res = mul(res,base)
        base = mul(base,base)
        n >>= 1
    return res


def dot(a,b):
    return reduce(xor,(mul(x,y) for x,y in zip(a,b,strict=True)),0)


def unary(word):
    return b''.join(bytes([0])+bytes([1])*h for h in word)


def pairs(number,width,low):
    result = bytearray()
    for j in reversed(range(width)):
        bit = (number>>j)&1
        result.extend((low+bit,low+1-bit))
    return bytes(result)


def swap(lane,low,bit):
    return 2*low+1-lane if bit and lane in (low,low+1) else lane


def inverse(q):
    s = [0]*len(q)
    for i,j in enumerate(q):
        s[j]=i
    return s


class Family:
    def __init__(self,m,p):
        assert m>=2 and m&(m-1)==0 and p>=1
        self.m=m
        t=2*p-1
        self.length=2*t-1
        self.steps=([('v',0)]+[('f',i) for i in range(self.length)]+[('u',0)]*2+
                    [('b',i) for i in reversed(range(self.length))]+[('v',0),('advance',0)])
        self.owner=[('B' if op in ('v','u') else 'A' if not (j&1) else 'B')
                    for op,j in self.steps]
        self.s=len(self.steps)
        iw,lw=(m-1).bit_length(),(self.s-1).bit_length()
        marker=bytes([1,1,1,1,1,2])
        self.prefix=[marker+pairs(h,lw,1) for h in range(self.s)]
        def names(pad):
            out = []
            for h,who in enumerate(self.owner):
                low=1 if who=='A' else 2
                layer=[]
                for i in range(m):
                    for j in range(1,4):
                        w=(self.prefix[h]+bytes([3 if pad and h==0 else 2])
                           +pairs(i,iw,low)+pairs(j-1,2,low)+pairs(h,lw,1)+bytes([2]))
                        layer.append(w)
                out.append(layer)
            return out
        self.names=names(False)
        if sum(len(unary(a[0])) for a in self.names)%65537==0:
            self.names=names(True)
        self.lens=[len(unary(a[0])) for a in self.names]
        self.stride=sum(self.lens)
        self.n=3*m*self.stride
        assert self.stride%65537
        self.groups=self.groups_by_owner()
        self.fold_constants()

    def groups_by_owner(self):
        groups=defaultdict(list)
        for h,layer in enumerate(self.names):
            after=self.prefix[(h+1)%self.s]
            for v,name in enumerate(layer):
                for r in range(len(name)):
                    key=name if not r else name[r:]+after
                    groups[key].append((h,r,v,name[r-1] if r else 2))
        ordered=sorted(groups)
        assert all(not b.startswith(a) for a,b in zip(ordered,ordered[1:]))
        result=[]
        for key in ordered:
            members=groups[key]
            h,r=members[0][:2]
            assert all(item[:2]==(h,r) for item in members)
            symbols={row[-1] for row in members}
            if len(symbols)>1:
                assert symbols==({1,2} if self.owner[h]=='A' else {2,3})
            result.append((h,r,[(v,prev) for _,_,v,prev in members],symbols))
        return result

    def successor(self,h,v,perms,masks):
        i,j=divmod(v,3)
        j+=1
        op,k=self.steps[h]
        if op in ('f','b'):
            i=perms[op,k][i]
        elif op in ('v','u'):
            j=swap(j,1 if op=='v' else 2,(masks[op]>>i)&1)
        else:
            i+=1
            if i==self.m:
                i,j=0,1+j%3
        return 3*i+j-1

    def owned(self,who,private_perms,masks):
        """A returns sweep one. B returns both later sweeps, with no access to A's data."""
        out=bytearray()
        threes=0
        for h,r,group,alphabet in self.groups:
            if len(alphabet)==1:
                a=next(iter(alphabet))
                if who=='A':
                    out.extend(bytes([a>1])*len(group))
                elif a>1:
                    out.extend(bytes([a>2])*len(group))
                    threes+=len(group) if a==3 else 0
            elif self.owner[h]==who:
                ordered=sorted(group,key=lambda pair:self.successor(h,pair[0],private_perms,masks))
                if who=='A':
                    out.extend(a>1 for _,a in ordered)
                else:
                    out.extend(a>2 for _,a in ordered)
                    threes+=sum(a==3 for _,a in ordered)
            elif who=='A':
                out.extend(bytes([1])*len(group))
            else:
                out.extend(bytes(sum(a==2 for _,a in group)))
        if who=='B':
            out.extend(bytes(threes))
        return bytes(out)

    def spelling(self,maps,masks):
        v=0
        text=bytearray()
        for _ in range(3*self.m):
            for h in range(self.s):
                text.extend(self.names[h][v])
                v=self.successor(h,v,maps,masks)
        assert v==0
        return unary(text)

    def fold_constants(self):
        m=self.m
        # Public residues for the index fields at every chain depth.
        self.g=[[0]*m for _ in range(self.length+1)]
        lane_cost=[[0,0],[0,0]]
        for a in range(3):
            remaining=(3-a)*m*self.stride-(m-1)*self.stride
            r=0
            lanes=[[a+1,a+1],[a+1,a+1]]
            for h,(op,_) in enumerate(self.steps):
                remaining-=self.lens[h]
                scale=power(256,remaining)
                base=crc(unary(self.names[h][0]),raw=True)
                lane_delta=[base^crc(unary(self.names[h][j]),raw=True) for j in range(3)]
                for i in range(m):
                    self.g[r][i]^=mul(scale,crc(unary(self.names[h][3*i]),raw=True))
                for v in range(2):
                    for u in range(2):
                        j=lanes[v][u]
                        lane_cost[v][u]^=mul(scale,lane_delta[j-1])
                        if op in ('v','u'):
                            lanes[v][u]=swap(j,1 if op=='v' else 2,v if op=='v' else u)
                r+=int(op=='f')-int(op=='b')
        self.w=[power(256,(m-1-i)*self.stride) for i in range(m)]
        f00,f01=lane_cost[0]
        f10,f11=lane_cost[1]
        self.cv,self.cu,self.cm=f10^f00,f01^f00,f11^f10^f01^f00
        self.base=MASK^mul(MASK,power(256,self.n))^mul(reduce(xor,self.w),f00)
        assert self.cm

    def evaluate(self,v,u,transport):
        """The public field coefficients can be regenerated for each index."""
        a=array('I',self.w)
        b=array('I',(w if (v>>i)&1 else 0 for i,w in enumerate(a)))
        c=array('I',(val^(self.cu if (u>>i)&1 else 0) for i,val in enumerate(self.g[-1])))
        e=array('I',(self.cm if (u>>i)&1 else 0 for i in range(self.m)))
        value=self.base^mul(self.cv,reduce(xor,b))
        for i in range(self.length//2):
            value^=dot(a,self.g[i])
            # Pulling through the inverse physical layer implements a forward push.
            left=('b',i)
            right=('f',self.length-1-i)
            moved=transport({left:(a,b),right:(c,e)})
            a,b=moved[left]
            c,e=moved[right]
            for j,g in enumerate(self.g[self.length-1-i]):
                c[j]^=g
        i=self.length//2
        value^=dot(a,self.g[i])
        key=('b',i)
        a,b=transport({key:(a,b)})[key]
        return value^dot(a,c)^dot(b,e)

    def folded(self,ps,v,u):
        """One call per owner, using only its left/right permutations."""
        def do_private(requests):
            moved={}
            for (op,i),vectors in requests.items():
                q=inverse(ps[i]) if op=='b' else ps[i]
                moved[op,i]=tuple(array('I',(arr[j] for j in q)) for arr in vectors)
            return moved
        return self.evaluate(v,u,do_private)
