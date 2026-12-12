"""Exact small marked difference solver. Standard library only.

No orbit order is used by presentation(), heights(), lifted() or assemble().
Caller supplies rank permutation and labels. The reference walk is a separate
test. Never use the exponential determinant checker at block scale.
"""
from collections import defaultdict
from itertools import product
from fractions import Fraction
import random

def inverse(last):
    return sorted(range(len(last)),key=last.__getitem__)

def presentation(P, p, word, parent):
    """Return equality components of tree edges and remaining equation rows."""
    n=len(P)
    stop=P.index(p)
    assert parent[0]==-1 and all(0<=parent[j]<j for j in range(1,n))
    good=[False]*n
    root=list(range(n))
    def top(x):
        while root[x]!=x:
            root[x]=root[root[x]];x=root[x]
        return x
    for j in range(1,n):
        a=parent[j]
        if (j!=stop and a!=stop and word[j]==word[a]
                and parent[P[j]]==P[a]):
            u,v=top(j),top(P[j])
            if u==v:return None
            root[v]=u;good[j]=True
    keys={}
    classes=[-1]
    for j in range(1,n):
        u=top(j);classes.append(keys.setdefault(u,len(keys)))
    reps=[i for i in range(n) if i!=stop and not good[i]]
    assert len(keys)==len(reps)
    return classes,reps,stop

def heights(P,p,word,parent,g):
    """Gauss-Jordan over Q. In the nonsingular case det must be ±1."""
    classes,reps,stop=g
    k=len(reps)
    paths=[[0]*k]
    for v in range(1,len(P)):
        x=paths[parent[v]].copy();x[classes[v]]+=1
        paths.append(x)
    A=[[Fraction(x-y) for x,y in zip(paths[P[i]],paths[i])]+[Fraction(len(word[i]))] for i in reps]
    det=1
    for j in range(k):
        a=next((a for a in range(j,k) if A[a][j]),None)
        if a is None:return None
        if a!=j:
            det=-det;A[j],A[a]=A[a],A[j]
        d=A[j][j];det*=d
        A[j]=[x/d for x in A[j]]
        for a in range(k):
            if a!=j and A[a][j]:
                d=A[a][j]
                A[a]=[x-d*y for x,y in zip(A[a],A[j])]
    assert abs(det)==1
    delta=[a[-1] for a in A]
    assert all(x.denominator==1 for x in delta)
    h=[0]
    for v in range(1,len(P)):h.append(h[parent[v]]+int(delta[classes[v]]))
    h=[x-h[p] for x in h]
    assert all(i==stop or h[P[i]]==h[i]+len(word[i]) for i in range(len(P)))
    return h,int(det)

# Laurent polynomials over the integers. A coefficient byte is encoded +1.
def plus(dest,x,offset=0,scale=1):
    for j,a in x.items():
        k=j+offset
        dest[k]=dest.get(k,0)+a*scale
        if not dest[k]:del dest[k]

def inc(x,j,a=1):
    x[j]=x.get(j,0)+a
    if not x[j]:del x[j]

def determinant(A):
    n=len(A)
    table=[{} for _ in range(1<<n)]
    table[0]={0:1}
    for s in range(1<<n):
        if not table[s] or s==(1<<n)-1:continue
        for j,v in enumerate(A[s.bit_count()]):
            if (s>>j)&1:continue
            sign=(-1)**((s>>(j+1)).bit_count())
            y=table[s|(1<<j)]
            for i,a in v.items():plus(y,table[s],i,sign*a)
    return table[-1]

def lifted(P,p,word,parent,g,h,sgn):
    cls,reps,stop=g
    k=len(reps)
    M=[[{} for _ in range(k)]]
    for j in range(1,len(P)):
        r=[x.copy() for x in M[parent[j]]];inc(r[cls[j]],-h[j]);M.append(r)
    cut=M[p]
    M=[[{**v} for v in row] for row in M]
    for row in M:
        for v,w in zip(row,cut):plus(v,w,0,-1)
    B=[]
    for i in reps:
        r=[{} for _ in range(k)]
        for x,y,z in zip(r,M[P[i]],M[i]):
            plus(x,y,len(word[i]));plus(x,z,0,-1)
        B.append(r)
    exponent=h[0]-sum(h[i] for i in reps)
    assert determinant(B)=={exponent:sgn}
    Q=[]
    for x in M[stop]:
        y={};plus(y,x,h[stop],-1);Q.append(y)
    return B,Q,exponent,sgn

def assemble(word,g,system,probe=None):
    """An optional probe supplies a new word value for every representative."""
    B,Q,exponent,sign=system
    cls,reps,stop=g
    def weight(i):
        return probe(i) if probe is not None else {j:b+1 for j,b in enumerate(word[i])}
    lifted=[a+[weight(i)] for i,a in zip(reps,B)]
    lifted.append(Q+[{j+sum(map(len,word))-len(word[stop]):v for j,v in weight(stop).items()}])
    out=determinant(lifted)
    return {i-exponent:a*sign for i,a in out.items()}

def scalar(x):
    edits={}
    z=bytearray();i=0
    while i<len(x):
        if x[i:i+4]==x[i:i+1]*4:
            if i+4==len(x):return None
            edits[i+4]=x[i:i+1]*x[i+4]
            z.extend(x[i:i+1]*(4+x[i+4]));i+=5
        else:z.append(x[i]);i+=1
    return edits,bytes(z)

def crc(v):
    c=0xffffffff
    for a in v:
        c^=a<<24
        for _ in range(8):c=((c<<1)^(0x04c11db7 if c>>31 else 0))&0xffffffff
    return (~c)&0xffffffff

# Forward CRC32/BZIP2 as an evaluation of the same polynomial. GF(2)[x]/G
# need only be a ring. No irreducibility is assumed.
def timesx(a):
    return ((a<<1)^(0x04c11db7 if a>>31 else 0))&0xffffffff
def mul(a,b):
    s=0
    while b:
        if b&1:s^=a
        b>>=1;a=timesx(a)
    return s
def power(n):
    a=2;s=1
    while n:
        if n&1:s=mul(s,a)
        n>>=1;a=mul(a,a)
    return s
def crc_terms(z,n):
    s=mul(0xffffffff,power(8*n))
    for i,a in z.items():s^=mul(a-1,power(8*(n-1-i)+32))
    return s^0xffffffff

def run():
    ledger=defaultdict(int); rng=random.Random(0x6162)
    def test(l,p):
        P=inverse(l);n=len(P)
        order=[p]
        while P[order[-1]]!=p:order.append(P[order[-1]])
        raw=[l[i:i+1] for i in P]
        data=b''.join(raw[j] for j in order)
        choices=[(raw,data)]
        if len(order)==n:
            parse=scalar(data)
            if parse and parse[0]:
                labels=raw.copy()
                for off,w in parse[0].items():labels[order[off]]=w
                choices.append((labels,parse[1]))
        for labels,expected in choices:
            # In addition to the line test a star and a seeded arbitrary parent.
            for tree in [list(range(-1,n-1)),[-1]+[0]*(n-1),[-1]+[rng.randrange(i) for i in range(1,n)]]:
                ledger['presentations']+=1
                g=presentation(P,p,labels,tree)
                if g is None:
                    ledger['equality_cycle']+=1
                    assert len(order)!=n
                    continue
                value=heights(P,p,labels,tree,g)
                if value is None:
                    ledger['singular']+=1
                    assert len(order)!=n
                    continue
                assert len(order)==n
                h,sgn=value;ledger['unimodular']+=1
                ledger['edited']+=int(labels!=raw)
                pos=0
                for i in order:
                    assert h[i]==pos
                    pos+=len(labels[i])
                ledger['zero_labels']+=sum(not w for w in labels)
                system=lifted(P,p,labels,tree,g,h,sgn)
                out=assemble(labels,g,system)
                assert out=={i:b+1 for i,b in enumerate(expected)}
                assert crc_terms(out,len(expected))==crc(expected)
                # Rerun the final linear functional on independent formal
                # impulse payloads. Their coefficients must locate whole classes.
                cls,reps,stop=g
                home={j:j for j in reps+[stop]}
                for j in range(n):
                    if j not in home:home[j]=home[tree[j]]
                if n<=5 or labels!=raw:
                    for j in reps+[stop]:
                        z=assemble(labels,g,system,lambda i:{0:1} if i==j else {})
                        w=defaultdict(int)
                        for i in range(n):
                            if home[i]==j:w[h[i]]+=1
                        assert z==w
                        ledger['impulses']+=1
    for alphabet,maxn in [(bytes([0,255]),7),(bytes([0,1,255]),5)]:
        for n in range(1,maxn+1):
            for it in product(alphabet,repeat=n):
                for p in range(n):test(bytes(it),p)
    for data in [b'banana',b'abbbba',b'\xff\xff\xff\xff\x00\x80',b'\x00\x00\x00\x00\xff\x01',b'aaabaaaa\x00',b'aaaa\xffb']:
        sa=sorted(range(len(data)),key=lambda i:data[i:]+data[:i])
        l=bytes(data[i-1] for i in sa)
        for p in range(len(l)):test(l,p)
    for key,value in sorted(ledger.items()):print(key,value)
if __name__=='__main__':run()
