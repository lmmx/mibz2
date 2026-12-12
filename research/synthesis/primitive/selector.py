"""Stable layers for the ordered-queue question. Python 3, stdlib only.

The constructor writes L without seeing the inverse permutation. All ranks
are zero based. An integer q denotes a candidate NAME, not its byte value.
"""
from itertools import combinations,product

C=tuple(range(4))
PAIRS=tuple(combinations(C,2))
BANKS=tuple((p,q) for q in C for p in C if p!=q)

def other(p,q):
    a=[r for r in C if r!=q]
    return a[(a.index(p)+1)%3]

def bit_choices(m):
    """All one-cycle paired permutations, small orders only."""
    for z in range(1<<m):
        u=tuple((z>>i)&1 for i in range(m))
        pi=[2*i+a for i,a in enumerate(u)]+[2*i+1-a for i,a in enumerate(u)]
        v=pi[0];d=1
        while v:
            v=pi[v];d+=1
        if d==2*m:yield u

def tape(k):
    """One paired cycle, m=2^(k-1), from a binary de Bruijn word."""
    a=[0]*(k+1)
    out=[]
    def visit(t,p):
        if t>k:
            if k%p==0:out.extend(a[1:p+1])
            return
        a[t]=a[t-p]
        visit(t+1,p)
        if not a[t-p]:
            a[t]=1;visit(t+1,t)
    visit(1,1)
    m=1<<(k-1)
    u=[-1]*m
    x=0
    for b in out[:k]:x=2*x+b
    for b in out[k:]+out[:k]:
        if x<m:u[x]=b
        x=(2*x+b)%(2*m)
    assert min(u)>=0
    return tuple(u)

def layer(m,on,j):
    """Return the input names at the two middle landings and the
    middle names at the output landings, as relative integers.
    0=A, 1=B, 2=R, and middle E,J reuse A,B.
    """
    if not on:j=0
    left=[];right=[]
    for i in range(m):
        dest=(i+2 if i<j else 0 if i==j else i+1) if on else i+1
        (left if i<j else right).append((dest,0))
        (left if i<m-j else right).append((m+1+i,1))
    right.append((int(on),2))
    assert len(left)==m and len(right)==m+1
    mid=[];out=[None]*(2*m+1)
    for g,part in enumerate([left,right]):
        for dest,c in sorted(part):
            mid.append(c);assert out[dest] is None;out[dest]=g
    assert None not in out
    return mid+out

class Design:
    def __init__(self,m):
        assert m>=2
        self.m=m
        # Reserve intervals of candidate *source* ranks by counting in
        # the unselected arrangement. All changes preserve bank totals.
        top=[3*m]*4
        def take(c,n):
            i=top[c];top[c]+=n;return i
        self.x={};self.s={};self.first={}
        for i,(a,b) in enumerate(PAIRS):
            for p,q in [(a,b),(b,a)]:
                self.x[p,q]=top[q]-3*m+sum(q in t for t in PAIRS[:i])*m
                self.first.setdefault(q,[]).append(p)
        self.g=[take(q,1) for q in C]
        self.t=[0]*4
        for q in C:
            self.t[q]=take(q,1)
            assert self.t[q]==3*m+1+q*m
            for p in self.first[q]:
                r=other(p,q)
                self.s[p,q]=take(r,m)
            assert take(q,2)==self.t[q]+1
        assert top==[6*m+4]*4
        self.bank={}
        for p,q in BANKS:
            a,b,r=(c for c in C if c!=p)
            self.bank[p,q]=a,b,r,take(a,m),take(b,m),take(r,1),take(a,m),take(b,m+1)
        # Lay out physical F intervals and assign their byte ordinals.
        self.letter={};self.start={};self.width={};self.n=0
        def section(name,w):
            assert w>0 and name not in self.letter
            self.letter[name]=len(self.letter)
            self.start[name]=self.n;self.width[name]=w;self.n+=w
        for t in PAIRS:
            section(('first',t),1);section(('left',t),m-1);section(('right',t),m)
        for q in C:section(('guard',q),1)
        for q in C:
            section(('donor',q),1);section(q,top[q])
        for key in BANKS:
            for role,w in [('E',m),('J',m+1),('out',1),('S',m),('Z',m)]:
                section((role,key),w)
        assert len(self.letter)==90 and self.n==132*m+72
        self.primary=self.start['guard',0]
        self.f=bytes(v for name,v in self.letter.items() for _ in range(self.width[name]))
        self.base=self.skeleton()

    def X(self,p,q,j):return self.start[q]+self.x[p,q]+j

    def skeleton(self):
        m=self.m;L=bytearray([255])*self.n
        def feed(relay,c,k):
            # Entire F block of the relay maps to a consecutive target
            # range in candidate c, in order. Its queue is now fixed.
            n=self.width[relay]
            i=self.start[c]+k
            assert k>=0 and k+n<=self.width[c] and all(z==255 for z in L[i:i+n])
            L[i:i+n]=bytes([self.letter[relay]])*n
        def land(name,c):
            i=self.start[name]
            assert L[i]==255;L[i]=self.letter[c]
        def inlet(key):
            a,b,r,i,u,v,e,h=self.bank[key]
            return b,u
        for i,t in enumerate(PAIRS):
            # Remove the outgoing edge at tape index zero in every tape
            # and direct it to the following tape's original input.
            a,b=t;u,v=inlet((b,a));feed(('left',t),u,v+1)
            feed(('right',t),*inlet((a,b)))
            if i+1<len(PAIRS):
                c,d=PAIRS[i+1]
                feed(('first',t),*inlet((d,c)))
            else:feed(('first',t),0,self.g[0])
        for q in C:
            land(('guard',q),q);land(('donor',q),q)
            for p in self.first[q]:
                r=other(p,q);i=self.X(p,q,0)
                L[i:i+m]=bytes([self.letter[r]])*m
            i=self.start[q]+self.t[q];L[i:i+2]=bytes([self.letter[q]])*2
            if q<3:feed(('donor',q),q+1,self.g[q+1])
            else:
                a,b=PAIRS[0];feed(('donor',q),*inlet((b,a)))
            pivot=('guard',q)
            for p in (x for x in C if x!=q):
                key=(p,q);a,b,r,i,u,v,e,h=self.bank[key]
                feed(pivot,r,v);pivot=('out',key)
                feed(('E',key),a,e);feed(('J',key),b,h)
                feed(('Z',key),a,i);feed(('S',key),other(p,q),self.s[key])
                self.put(L,key,False,0)
            feed(pivot,q,self.t[q]+2)
        assert 255 not in L[12*m:]
        return L

    def put(self,L,key,active,j):
        abc=self.bank[key][:3]
        data=bytes(self.letter[abc[x]] for x in layer(self.m,active,j))
        i=self.start['E',key];L[i:i+len(data)]=data

    def build(self,data,choice=None):
        L=self.base.copy()
        for t,u in zip(PAIRS,data):
            a,b=map(self.letter.get,t)
            i=self.start['first',t]
            for x in u:
                L[i+x]=a;L[i+1-x]=b;i+=2
        if choice is not None:
            p,q,j=choice
            assert p!=q and 0<=j<self.m
            s=self.start['donor',q];v=self.X(p,q,j)
            L[s],L[v]=L[v],L[s]
            self.put(L,(p,q),True,j)
        return bytes(L)
