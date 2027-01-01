import bz2,random,sys
rng=random.Random(int(sys.argv[2])); out=open(sys.argv[1],'wb'); meta=open(sys.argv[1]+'.tsv','w')
N=899_000
def word():
    L=rng.choice([1,1,2,2,2,3,4,5,7,8,16,31,64]); A=rng.choice([1,2,2,3,4,26])
    return bytes(97+rng.randrange(A) for _ in range(L))
def fib(n,a=b'a',b=b'b'):
    x,y=a,b
    while len(y)<n: x,y=y,y+x
    return y[:n]
for i in range(int(sys.argv[3])):
    k=rng.randrange(7)
    if k==0: s=b''.join(word()*rng.randrange(1,200000) for _ in range(rng.randrange(1,5)))
    elif k==1:
        a,b=word(),word(); s=b''.join(a*rng.randrange(1,5000)+b*rng.randrange(1,5000) for _ in range(rng.randrange(1,20)))
    elif k==2: s=fib(N,word(),word())
    elif k==3:
        p=rng.randrange(2,2000); s=bytes(97+rng.randrange(2) for _ in range(p))
    elif k==4:
        a,b=word(),word(); q=rng.randrange(1,3000); s=(a*q+b)
    elif k==5:
        # two-letter alternations with a drift: (ab)^i a (ab)^(i+1) a ...
        i0=rng.randrange(1,400); s=b''.join(b'ab'*(i0+j)+b'a' for j in range(rng.randrange(1,60)))
    else:
        s=word()*rng.randrange(1,N); s=s[:N//2]+word()+s[:N//2]
    s=(s*(N//max(1,len(s))+1))[:N] if k not in(0,) or rng.random()<.5 else s[:N]
    s=s or b'a'
    out.write(bz2.compress(s,9)); meta.write(f'{i}\t{k}\t{len(s)}\n')
