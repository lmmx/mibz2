"""Test one-controller constructions and obstructions on unknown shuffles."""
from check import *
from sign import spectrum

def one(n,parity):
    # Zero at j. P maps j to 0, i<j to i+1. Relative to
    # the smallest j with the same parity, this is a rotation on
    # [parity,j]. Use the same cyclic order for the global return.
    v=list(range(n))
    if parity:v[:2]=[1,0]
    return tuple((x+1)%n for x in v)

def two(n):
    # Exactly two zeros, at positions of the same parity.
    return ((n-1)//2*2,1,
            *[i-3 if i%2 else i+1 if i+1<n else n-3 for i in range(2,n)])
def paired(k,e):
    # Route the first outputs to the successive first inputs,
    # and similarly for the second outputs. Flip at the wrap
    # if the switches themselves have even parity.
    return tuple(2*((i+1)%k)+(j^int(i+1==k and e==0))for i in range(k)for j in range(2))
def direct():
    count=0
    for k in range(1,14):
        for d in product(range(2),repeat=k):
            p=tuple(2*i+(j^d[i]) for i in range(k) for j in range(2))
            for e in (0,1):
                q=paired(k,e)
                assert cycles(compose(q,p))==1+int(e!=sum(d)%2);count+=1
    print('paired switches, both control bits',count)
    count=0
    for n in range(2,257):
        for i in range(n):
            q=one(n,i%2)
            p=tuple(j+1 if j<i else 0 if j==i else j for j in range(n))
            assert cycles(compose(q,p))==1;count+=1
    print('one in arbitrary position',count)
    count=0
    for n in range(4,129):
        q=two(n)
        assert sorted(q)==list(range(n))
        for a,b in combinations(range(n),2):
            if (a^b)&1:continue
            p=tuple(0 if i==a else 1 if i==b else i+2-(i>a)-(i>b) for i in range(n))
            assert cycles(compose(q,p))==1;count+=1
    print('two on the same parity',count)
    print('even 2+2 impossibility',spectrum(2,2,0))

def levels():
    # Generalization. A tree-preserving permutation is one
    # switch at each inner vertex in the order of the source.
    count=0
    for b in range(1,11):
        n=2**b
        for k in range(64):
            d=[rng.randrange(2) for i in range(n)]
            test=k%2
            if test:
                for r in range(b):
                    i=1<<r
                    d[i]^=1^(sum(d[i:2*i])%2)
            p=[]
            for i in range(n):
                v=0
                for r in range(b):
                    x=(n+i)>>(b-r)
                    v=2*v+(((i>>(b-r-1))&1)^d[x])
                p.append(v)
            assert (cycles(p)==1)==all(sum(d[1<<r:2<<r])%2==1 for r in range(b))
            count+=1
    print('nested switch levels',count)
if __name__=='__main__':direct();levels()
