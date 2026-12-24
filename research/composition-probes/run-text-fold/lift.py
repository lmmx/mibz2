"""P. Lift all permissible gap locations as one interval per depth."""
from bisect import bisect_right
from itertools import product,combinations
from fold import runs,plain
from halo import strips
from predict import decode


def choose(R,penalty):
    value={}
    best,last=0,None
    pred=[]
    for i,(c,w) in enumerate(R):
        score,j=value.get(c,(0,None))
        if score<best-penalty:score,j=best-penalty,last
        pred.append(j)
        score+=w
        value[c]=(score,i)
        if score>best:best,last=score,i
    taken=[]
    while last is not None:
        taken.append(last)
        last=pred[last]
    groups=[]
    S=list(strips(R))
    for j in taken[::-1]:
        t,e,d,c=S[j]
        if not groups or groups[-1][-1][-1]!=c:groups.append([])
        g=groups[-1]
        if g:assert g[-1][1]==t
        g.append((t,e,d,c))
    return groups,best


def lift(groups,mode='min',show=False):
    byF=sorted(groups,key=lambda g:g[0][0])
    start=[g[0][0]for g in byF]
    cuts=[]
    def at(g,q):
        for t,e,d,c in g:
            if t<=q<e:return q+d
        raise AssertionError
    def rank(g,x):
        for t,e,d,c in g:
            if x<=e+d:return max(t,x-d)
        raise AssertionError
    for A,B in zip(groups,groups[1:]):
        a=A[-1][1]+A[-1][2]
        b=B[0][0]+B[0][2]
        stack=[]
        while True:
            assert a<=b
            if mode=='left':b=a
            if mode=='right':a=b
            j=bisect_right(start,a)-1
            if show:print('candidates',a,b)
            if j<0 or a==start[j] or a>=byF[j][-1][1]:
                y=a
                break
            g=byF[j]
            if g[-1][1]<=b:
                y=g[-1][1]
                break
            stack.append((a,b,g))
            a,b=at(g,a-1)+1,at(g,b)
        cuts.append(y)
        while stack:
            l,r,g=stack.pop()
            y=rank(g,y)
            assert l<=y<=r
            cuts.append(y)
    assert len(cuts)==len(set(cuts))
    return sorted(cuts)


def partition(R,penalty,mode='min',show=False):
    groups,value=choose(R,penalty)
    n=sum(w for c,w in R)
    cells=[0,*lift(groups,mode,show),n]
    labels={}
    for g in groups:
        for t,e,d,c in g:
            x=t+d
            while x<e+d:
                i=bisect_right(cells,x)-1
                if i in labels:assert labels[i]==c
                labels[i]=c
                x=cells[i+1]
    assert len(labels)==len(cells)-1
    rows=[[]for _ in cells[:-1]]
    earned=0
    for t,e,d,c in strips(R):
        while t<e:
            x=t+d
            i=bisect_right(cells,x)-1
            w=min(e-t,cells[i+1]-x)
            rows[i].append((x,t,w,c))
            if labels[i]==c:earned+=w
            t+=w
    assert value==earned-penalty*(len(groups)-1)
    if show:print('groups',groups,'score',value,'boundaries',cells)
    return cells,rows,labels


def exhaustive(R,penalty,groups,score,cuts):
    # Independent optimization over every colouring at run granularity.
    alphabet=set(c for c,w in R)
    brute=max(sum(w for (c,w),d in zip(R,col) if c==d)-penalty*sum(a!=b for a,b in zip(col,col[1:]))
              for col in product(alphabet,repeat=len(R)))
    assert brute==score
    n=sum(w for c,w in R)
    arcs=[(y+d,j,y) for j,g in enumerate(groups)for t,e,d,c in g for y in range(t,e)]
    # For each cell, consistent core and consistent target cell suffice.
    def legal(z):
        f={}
        for s,i,t in arcs:
            a=bisect_right(z,s)
            v=i,bisect_right(z,t)
            if a in f and f[a]!=v:return False
            f[a]=v
        return True
    assert legal(cuts)
    assert all(not legal(z)for k in range(len(groups)-1,len(cuts))
               for z in combinations(range(1,n),k))


if __name__=='__main__':
    found=set()
    cy=0
    for q,lim in [(2,10),(3,6)]:
        for n in range(1,lim+1):
            for l in product(range(q),repeat=n):
                L=bytes(l);R=runs(L)
                for penalty in (1,2,4):
                    groups,value=choose(R,penalty)
                    cuts=lift(groups)
                    exhaustive(R,penalty,groups,value,cuts)
                    A=partition(R,penalty)
                    for mode in ['left','right']:
                        old=lift(groups,mode)
                        assert len(cuts)<=len(old)
                        if len(old)>len(cuts) and mode not in found:
                            print(mode,L,penalty,old,'min',cuts)
                            partition(R,penalty,show=True)
                            found.add(mode)
                    for p in range(n):
                        assert decode(R,p,0,0,supply=A)==plain(L,p)
                        cy+=1
    assert len(found)==2
    for L,p,penalty in [(b'nnbaaa',3,1),(b'hbcaafaaaa',4,1),(b'aba',1,1),(b'baaaaaaaa',3,1)]:
        a=partition(runs(L),penalty,show=True)
        print('output',L,p,decode(runs(L),p,0,0,True,a))
    print(cy,'exact lifted partitions and outcomes')
