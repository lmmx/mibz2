from check import cycles,compose,permutations,wires,combinations
import math
def rotations(n):
    if n==1:yield (0,)
    for t in permutations(range(1,n)):
        v=(0,*t);q=[0]*n
        for i,j in enumerate(v):q[v[i-1]]=j
        yield tuple(q)
def inv(p):return tuple(p.index(i)for i in range(len(p)))

def spectrum(a,b,e):
    n=a+b
    G=[]
    for word in combinations(range(n),a):
        x=wires(tuple(int(i not in word)for i in range(n)),2)
        if (n-cycles(x))%2==e:G.append(x)
    if not G:return 0,0,None
    h=inv(G[0])
    G=[compose(h,p)for p in G]
    hits=0;first=None
    for q in rotations(n):
        if all(cycles(compose(q,p))==1 for p in G):
            hits+=1
            if first is None:first=q
    return len(G),hits,first
if __name__=='__main__':
  for n in range(2,10):
    for k in range(1,n//2+1):
        for parity in (0,1):
            print(k,n-k,parity,*spectrum(k,n-k,parity),flush=True)
