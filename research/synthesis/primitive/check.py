"""Independent checks of the selector design. No reliance on supplied P."""
from selector import Design, PAIRS, BANKS, bit_choices, tape
import random
from array import array

def inverse(word):
    q=[array('I') for _ in range(90)]
    for i,c in enumerate(word):q[c].append(i)
    return q,array('I',(j for p in q for j in p))

def audit(d,inputs,choices):
    n=d.n;m=d.m;f=d.f
    base=d.build(inputs)
    q0,_=inverse(base)
    expected=bytes(sorted(base))
    assert f==expected
    ret0=[]
    for idx,(t,u) in enumerate(zip(PAIRS,inputs)):
        k=idx*2*m
        part=[k+2*i+a for i,a in enumerate(u)]+[k+2*i+1-a for i,a in enumerate(u)]
        # Independent one-cycle check on each data permutation.
        x=k
        for i in range(2*m):
            assert not i or x!=k
            x=part[x-k]
        assert x==k
        ret0.extend(part)
    ret0[::2*m]=ret0[2*m::2*m]+ret0[:1]
    steps=0
    for p,q,j in choices:
        L=d.build(inputs,(p,q,j))
        streams,P=inverse(L)
        for a,stream in enumerate(streams):
            assert len(stream)==len(q0[a])
            if a not in [d.letter[x] for x in range(4) if x!=p]:
                assert stream==q0[a]
            else:
                guard=d.start['guard',list(d.letter)[a]]
                assert stream[3*m]==guard and stream[:3*m+1]==q0[a][:3*m+1]
        # A single marked lap plus its return on every physical tape row.
        x=0;prev=0
        for h in range(n):
            x=P[x]
            assert x or h==n-1
            if x<12*m:
                assert ret0[prev]==x
                prev=x
        assert x==0
        # Detect every quartet without using the proposed formula.
        hits=[i for i in range(n) if f[i]==f[P[i]]==f[P[P[i]]]==f[P[P[P[i]]]]]
        assert len(hits)==1
        path=[hits[0]]
        for _ in range(4):path.append(P[path[-1]])
        pair=tuple(sorted((p,q)))
        h=PAIRS.index(pair)
        addr=2*m*h+2*j+(inputs[h][j]^(q==pair[1]))
        s=d.start[q]+d.t[q]
        assert path==[s+2,s+1,s,d.X(p,q,j),addr]
        assert d.primary not in path and L[addr]==d.letter[q] and f[addr]!=d.letter[q]
        steps+=1
    return steps

def all_choices(m):return [(*k,j) for k in BANKS for j in range(m)]

def main():
    rng=random.Random(0xdeface)
    for m in [2,4,8,16]:
        b=list(bit_choices(m));assert len(b)==(1<<m)//(2*m)
        d=Design(m)
        from itertools import product
        if m<=4:worlds=list(product(b,repeat=6))
        else:worlds=[tuple(rng.choice(b) for _ in PAIRS) for _ in range(12)]
        trials=sum(audit(d,w,all_choices(m)) for w in worlds)
        print('m',m,'n',d.n,'primitive tapes',len(b),'worlds',len(worlds),'queries',trials)
    for k in [7,10,13]:
        m=1<<(k-1);d=Design(m);u=tape(k)
        cases=[(p,q,[0,m-1,m//2,rng.randrange(m)][i%4]) for i,(p,q) in enumerate(BANKS)]
        trials=audit(d,[u]*6,cases)
        print('m',m,'n',d.n,'bits per tape',m-k,'queries',trials)
if __name__=='__main__':main()
