"""Construct two assignments producing identical comparison digits."""
from collections import defaultdict, deque, Counter
from itertools import permutations
from random import Random
from orbitals import classify, necklaces, sizes, digit

def refine(g,f,tags=None):
    buckets=defaultdict(list)
    for x,z in enumerate(g):buckets[z,g[f[x]],tags[x] if tags else 0].append(x)
    fibres=list(map(frozenset,buckets.values()))
    cells=fibres
    while True:
        at={x:c for c in cells for x in c}
        later=[]
        for b in fibres:
            parts=defaultdict(list)
            for x in b:parts[at[f[x]]].append(x)
            if all(len(c)==len(v) for c,v in parts.items()):
                later.extend(map(frozenset,parts.values()))
            else:
                assert at[next(iter(b))]==b
                later.append(b)
        if len(later)==len(cells):break
        cells=later
    edges={}
    for a in cells:
        if len(a)==1:continue
        v=frozenset(f[x] for x in a)
        inc=Counter(at[x] for x in v)
        if v in inc:
            edges[a]=[v]
        else:
            assert a in fibres
            edges[a]=[c for c,n in inc.items() if n<len(c)]
            assert edges[a]
    return edges

def shortest(edges):
    best=[]
    for a in edges:
        seen={a};q=deque([[a]])
        while q:
            p=q.popleft()
            if best and len(p)>=len(best):break
            if a in edges[p[-1]]:
                best=p;break
            for b in edges[p[-1]]:
                if b not in seen:
                    seen.add(b)
                    q.append(p+[b])
    return best

def collision(g,f,tags=None):
    edges=refine(g,f,tags)
    if not edges:return None
    c=shortest(edges)
    n=len(c);assert n
    base=list(range(len(f)));inv=base.copy()
    for i,x in enumerate(f):inv[x]=i
    def partial(i):return {f[x] for x in c[i]}!=c[(i+1)%n]
    # A true cycle visiting several turns gives a rotation
    # commuting with f on its whole orbit.
    def rotate(orbit):
        a=base[:]
        for j,x in enumerate(orbit):a[x]=orbit[(j+n)%len(orbit)]
        return base,a,"rotation",n
    if not any(map(partial,range(n))):
        turn={x:x for x in c[0]}
        for _ in c:turn={x:f[y] for x,y in turn.items()}
        if all(x==y for x,y in turn.items()):
            u,v,*_=sorted(c[0]);turn[u]=v;turn[v]=u
        a=base[:]
        for cell in c:
            assert set(cell)==turn.keys()
            for x,y in turn.items():a[x]=y
            turn={f[x]:f[y] for x,y in turn.items()}
        return base,a,"bijection",n
    i=next(i for i in range(n) if partial(i))
    c=c[i:]+c[:i]
    cuts=[i for i in range(n) if partial(i)]+[n]
    cells=[c[j] for j in cuts[:-1]]
    # Contract full bijections following each proper intersection.
    jump={};back={}
    for i,j in zip(cuts,cuts[1:]):
        for x in c[i]:
            y=f[x]
            if y not in c[(i+1)%n]:continue
            for _ in range(i+1,j):y=f[y]
            assert y in c[j%n] and y not in back
            jump[x]=y;back[y]=x
        assert 0<len(c[j%n]&back.keys())<len(c[j%n])
    # On a finite path sort by remaining length, then by endpoint.
    # Look explicitly for a directed cycle, which we can use instead.
    priority={};core=set()
    for x in jump:
        last=x;steps=0
        while last in jump and steps<=len(jump):
            last=jump[last];steps+=1
        if steps>len(jump):
            a=x;orbit=[]
            while not orbit or a!=x:orbit.append(a);a=f[a]
            assert len(orbit)%n==0
            if len(orbit)>n:return rotate(orbit)
            core=set(orbit)
            break
        priority[x]=(steps,-last)
    pairs=[None]*n
    for i,cell in zip(cuts,cells):
        new=cell-back.keys()
        if core:
            incoming,=cell&core
            extra=min(new)
        else:
            def rank(x):return priority.get(x,(0,-x))
            primary=max(cell,key=rank)
            incoming=max(cell&back.keys(),key=rank)
            extra=primary if primary in new else min(new)
        pairs[i]={incoming,extra}
    for i,j in zip(cuts,cuts[1:]):
        for h in range(j-1,i,-1):
            pairs[h]={inv[x] for x in pairs[(h+1)%n]}
            assert pairs[h]<=c[h]
    exchange=base.copy();reserved=set();ranges=defaultdict(list)
    for i in range(n):
        u,v=pairs[i];exchange[u]=v;exchange[v]=u
    for i in cuts[:-1]:
        current={f[x] for x in pairs[i]};next_pair=pairs[(i+1)%n]
        v,=current&next_pair
        z,=current-next_pair
        w,=next_pair-current
        assert exchange[z]==z and exchange[v]==w and g[v]==g[w]==g[z]
        assert not (reserved&{v,z,w})
        reserved.update((v,z,w));ranges[g[v]].extend([v,z,w])
    # Assign each exceptional triple consecutive slots. Fill all
    # other slots in group order. Only a group-local order is needed.
    for x in base:
        if x not in reserved:ranges[g[x]].append(x)
    order={k:iter(v) for k,v in ranges.items()}
    sigma=base.copy()
    for x in base:sigma[next(order[g[x]])]=x
    return sigma,[sigma[y] for y in exchange],"triple",n

def check(g,f,stats):
    outcome=collision(g,f)
    if outcome is None:
        stats["full"]+=1
        return
    a,b,kind,n=outcome
    assert a!=b
    groups=defaultdict(list)
    for x,k in enumerate(g):groups[k].append(x)
    def view(s):
        assert sorted(s)==list(range(len(f)))
        p=[None]*len(f)
        for x,y in enumerate(s):
            assert g[x]==g[y]
            p[y]=s[f[x]]
        return digit(groups.values(),p)
    assert view(a)==view(b),(g,f,a,b,kind,n)
    stats[kind]+=1;stats["max"]=max(stats["max"],n)

def run():
    for n in range(1,9):
        stats=Counter()
        for shape in sizes(n):
            g=[j for j,k in enumerate(shape) for _ in range(k)]
            seen=set()
            for f in permutations(range(n)):
                key=necklaces(g,f)
                if key in seen:continue
                seen.add(key)
                assert bool(classify(g,f)[2])==bool(refine(g,f))
                check(g,f,stats)
        print(n,sorted(stats.items()),flush=True)
    rand=Random(20261212);stats=Counter()
    for _ in range(30000):
        n=rand.randint(2,70);k=rand.randint(1,n//2+1)
        g=sorted(rand.randrange(k) for _ in range(n))
        f=list(range(n));rand.shuffle(f)
        check(g,f,stats)
    print("random",sorted(stats.items()))
if __name__=="__main__":run()
