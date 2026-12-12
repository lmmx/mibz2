"""Independent finite check of cell refinement versus the image of routing digits."""
from itertools import permutations
from collections import Counter, defaultdict
from math import factorial, prod
from sys import argv

def sizes(n,m=1):
    if n==0:
        yield ()
    for k in range(m,n+1):
        for t in sizes(n-k,k):
            yield (k,)+t

def necklaces(g,f):
    seen=0;cycles=[]
    for j in range(len(f)):
        if (seen>>j)&1:continue
        x=j;t=[]
        while not ((seen>>x)&1):
            seen|=1<<x;t.append(g[x]);x=f[x]
        cycles.append(min(tuple(t[h:]+t[:h]) for h in range(len(t))))
    return tuple(sorted(cycles))

def digit(groups,f):
    # full observation, only direct comparisons in each group
    d=0
    for z in groups:
        for i,x in enumerate(z):
            d=d*(len(z)-i)+sum(f[a]<f[x] for a in z[i+1:])
    return d

def classify(g,f):
    initial=defaultdict(set)
    for x,y in enumerate(f):initial[g[x],g[y]].add(x)
    initial=list(initial.values())
    cells=[set()]*len(f)
    for t in initial:
        for y in t:cells[y]=t
    st0=sum(len(t) for t in initial if len(t)>1)
    # A weaker, individual dependency test for comparison.
    known={x for x in range(len(f)) if len(cells[x])==1}
    while True:
        frozen=len(known)
        for t in initial:
            if all(f[x] in known for x in t):known.update(t)
        if len(known)==frozen:break
    rounds=0
    while True:
        revived=False;new=cells[:]
        for t in initial:
            image={f[x] for x in t}
            if all(cells[y]<=image for y in image):
                for x in t:
                    split={a for a in t if f[a] in cells[f[x]]}
                    assert split<=cells[x]
                    revived|=split!=cells[x];new[x]=split
        if not revived:break
        rounds+=1;cells=new
    return st0,len(f)-len(known),sum(len(t)>1 for t in cells),rounds

def verify(length):
    stats=Counter();minima={}
    for shape in sizes(length):
        g=[j for j,k in enumerate(shape) for _ in range(k)]
        groups=[[i for i,a in enumerate(g) if a==j] for j in range(len(shape)) if shape[j]>=2]
        size=prod(map(factorial,shape))
        orbits={}
        for f in permutations(range(length)):
            key=necklaces(g,f)
            if key not in orbits:orbits[key]=[f,0,set()]
            obs=orbits[key]
            obs[1]+=1
            obs[2].add(digit(groups,f))
        stats["profiles"]+=1
        for key,(f,order,values) in orbits.items():
            assert size%order==0
            image=len(values)
            initial,unknown,rem,rounds=classify(g,f)
            if (rem==0)!=(image==size):
                raise AssertionError((g,f,(initial,unknown,rem,rounds),image,order,size,key))
            if not rem and unknown:minima.setdefault("set", (shape, f))
            if rem and order==size:minima.setdefault("loss",(shape,f))
            stats["orbits"]+=1;stats["permutations"]+=order
            stats["full"]+=not rem;stats["partial"]+=bool(rem)
            stats["symmetry"]+=order<size
            stats["set"]+=not rem and bool(unknown)
            stats["depth"]=max(stats["depth"],rounds)
            stats["missing"]+=size-image;stats["possible"]+=size
    assert stats["permutations"]==stats["profiles"]*factorial(length)
    print(length,*[stats[x] for x in "profiles permutations orbits full partial symmetry set depth missing possible".split()],flush=True)
    if length<=9 and minima:print(" examples",minima,flush=True)
if __name__=="__main__":
    print("n profiles permutations orbits full partial symmetry set depth missing possible")
    for n in range(1,int(argv[1] if len(argv)>1 else 8)+1):verify(n)
