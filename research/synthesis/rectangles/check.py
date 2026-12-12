"""Exhaustively compare observed tables to the proposed product of shuffles."""
from itertools import product,permutations,combinations
from collections import defaultdict
from math import comb,factorial,prod
from random import Random
import sys
rng=Random(72648)

def trees(n):
    if n==1:yield ()
    for i in range(1,n):
        for l in trees(i):
            for r in trees(n-i):yield (l,r)
def balanced(n):
    if n<2:return ()
    return (balanced(n//2),balanced(n-n//2))
class Tree:
    def __init__(self,root):
        self.nodes=[];self.n=0;self.kids={}
        def visit(t,x):
            a=self.n
            if t:
                self.nodes.append(x)
                visit(t[0],x+'0')
                visit(t[1],x+'1')
                self.kids[x]=self.kids[x+'0']+self.kids[x+'1']
            else:
                self.kids[x]=(a,)
                self.n+=1
        visit(root,'')
    def front(self,cuts,x=''):
        if x in cuts:
            yield from self.front(cuts,x+'0');yield from self.front(cuts,x+'1')
        else:yield x

def downsets(x,y):
    decisions=sorted(product(x.nodes,y.nodes),key=lambda p:len(p[0])+len(p[1]))
    if len(decisions)>10:
        yield set();yield set(decisions)
        for _ in range(4):
            take=rng.random()
            Q=set()
            for a,b in decisions:
                if (not a or (a[:-1],b) in Q) and (not b or (a,b[:-1]) in Q) and rng.random()<take:
                    Q.add((a,b))
            yield Q
        return
    def make(i,D):
        if i==len(decisions):
            yield D
            return
        yield from make(i+1,D)
        a,b=decisions[i]
        if (not a or (a[:-1],b) in D) and (not b or (a,b[:-1]) in D):
            yield from make(i+1,D|{(a,b)})
    yield from make(0,set())

def types(x,y,D):
    return tuple((x.kids[a+i],y.kids[b+j])
                 for a,b in sorted(D)for i in '01' for j in '01')
def classify(t,w):
    return tuple(sum(w[i] in s for i in u) for u,s in t)

def wires(w,h):
    c=[0]*h
    for a in w:c[a]+=1
    base=[sum(c[:i])for i in range(h)]
    p=[]
    for a in w:
        p.append(base[a]);base[a]+=1
    return tuple(p)

def cycles(p):
    n=len(p);seen=set();num=0
    for i in range(n):
        if i in seen:continue
        num+=1
        while i not in seen:seen.add(i);i=p[i]
    return num
def compose(q,p):return tuple(q[i]for i in p)

def obs(x,y,D,w):
    f=[]
    for b in y.nodes:
        for a in x.front({j for j,t in D if t==b}):
            bits=tuple(int(w[i]in y.kids[b+'1']) for i in x.kids[a] if w[i] in y.kids[b])
            f.append(bits)
    return tuple(f)

def inverse(x,y,D,lists):
    t=iter(lists);m={'':list(range(x.n))};w=[None]*x.n
    for b in y.nodes:
        left=[];right=[]
        for a in x.front({j for j,v in D if v==b}):
            pos=[i for i in m[b]if i in x.kids[a]]
            bits=next(t)
            assert len(bits)==len(pos)
            for val,i in zip(bits,pos):(left,right)[val].append(i)
        m[b+'0']=left;m[b+'1']=right
    for b,r in m.items():
        if b not in y.nodes:
            for i in r:w[i]=y.kids[b][0]
    assert None not in w
    return tuple(w)

def parity(z,k):
    return 0 if k%2 and z%2 else comb((z+k)//2,z//2)

def test(x,y,W,D):
    t=types(x,y,D);family=defaultdict(dict)
    for w in W:
        s=classify(t,w)
        f=obs(x,y,D,w)
        assert inverse(x,y,D,f)==w
        assert f not in family[s]
        family[s][f]=wires(w,y.n)
    moves=amb=0
    for G in family.values():
        h=next(iter(G));mult=tuple((len(g),sum(g)) for g in h)
        assert len(G)==prod(comb(n,k) for n,k in mult)
        assert abs(sum((-1)**(x.n-cycles(p)) for p in G.values()))==prod(parity(n-k,k) for n,k in mult)
        amb+=len(G)>1
        for f,p in G.items():
            assert tuple((len(g),sum(g))for g in f)==mult
            for k,g in enumerate(f):
                for j in range(1,len(g)):
                    if g[j-1:j+1]!=(0,1):continue
                    e=f[:k]+(g[:j-1]+(1,0)+g[j+1:],)+f[k+1:]
                    q=G[e]
                    assert sum(a!=b for a,b in zip(p,q))==2
                    v=list(range(x.n));rng.shuffle(v)
                    assert abs(cycles(compose(v,p))-cycles(compose(v,q)))==1
                    moves+=1
    return (1,len(W),len(family),amb,moves)

def census():
    total=[0]*5
    for n in range(2,7):
        for h in range(2,n+1):
            if n>4 and h not in {2,3,n}:continue
            xs=list(trees(n)) if n<=4 else [balanced(n)]
            ys=list(trees(h)) if n<=4 else [balanced(h)]
            if h==n:W=list(permutations(range(n)))
            else:W=[w for w in product(range(h),repeat=n)if len(set(w))==h]
            for u,v in product(xs,ys):
                x,y=Tree(u),Tree(v)
                tables=sorted({tuple(w.count(i)for i in range(h))for w in W})
                for hi in tables:
                    family=[w for w in W if tuple(w.count(i)for i in range(h))==hi]
                    for D in downsets(x,y):
                        z=test(x,y,family,D)
                        total=[a+b for a,b in zip(total,z)]
        print('through',n,'families tested / words / cells / ambiguous / swaps',*total,flush=True)

def gap():
    # Query only the two leaves against themselves in each pair.
    n=6
    z=Tree((((),()),(((),()),((),()))))
    D={('0','0'),('10','10'),('11','11')}
    t=types(z,z,D)
    p=(2,1,4,3,0,5)
    family=[v for v in permutations(range(n))if classify(t,v)==classify(t,p)]
    assert len(family)==2
    q=tuple(i^1 for i in range(n))
    assert all(cycles(compose(q,v))==1 for v in family)
    print('nonhereditary',family,'both primitive with',q)

def bitreverse():
    for b in range(1,12):
        n=2**b
        p=[int(f'{i:0{b}b}'[::-1],2) for i in range(n)]
        keys=set()
        for i,j in enumerate(p):
            for k in range(b):
                z=i^(1<<k);assert p[z]==j^(1<<(b-1-k))
                if i<z:keys.add((i>>(k+1),j>>(b-k),k))
        assert len(keys)==n*b//2
        print('reverse',n,'last layer',len(keys))
if __name__=='__main__':
    gap();bitreverse();census()
