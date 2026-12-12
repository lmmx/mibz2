"""Write a small decision tree with a feasible integer-scaled dual at each leaf."""
from pathlib import Path
import sys
import numpy as np
from linear import read, solve


def dual(y, w, a, c):
    for d in [1,2,3,4,6,12,24,120,2520,360360]:
        z = np.rint(y*d).astype(np.int64)
        if np.all(z>=0) and np.all(z<=w*d) and np.all(a@z<=c*d) and abs(z.sum()/d-y.sum())<1e-6:
            return d,z
    raise ValueError("increase denominator")


class Search:
    def __init__(self, c, a, w):
        self.c, self.a, self.w = c,a,w
        self.budget, self.plan = int(w.sum()+1), None
        self.depth = self.nodes = self.branches = 0

    def price(self, x):
        y = x.astype(np.int64)
        cost = int(self.c@y + self.w@(self.a.T@y==0))
        if cost < self.budget:
            self.budget,self.plan = cost, np.flatnonzero(x).tolist()
        return cost

    def node(self, use, free, live, depth):
        self.nodes += 1
        self.depth=max(self.depth,depth)
        c,w=self.c[free],self.w[live]
        a=self.a[:,live][free,:].tocsc()
        x,y = solve(c,a,w)
        d,z = dual(y,w,a,c)
        fixed = int(self.c@use)
        bound = (int(z.sum())+d-1)//d+fixed
        if not depth:
            self.lb = int(z.sum())/d
            self.scale = d
        probe = use.copy()
        probe[free] = x>=.5
        self.price(probe)
        frac = (x>1e-6)&(x<1-1e-6)
        if bound < self.budget:
            assert np.any(frac)
            # Additional candidates by choosing one fractional name at a time.
            # Branching correctness has no dependence on how these are chosen.
            q=np.flatnonzero(frac)
            for j in q:
                probe[free[j]] ^= 1
                if self.price(probe)==bound:
                    break
                probe[free[j]] ^= 1
        if bound>=self.budget:
            nonzero=np.flatnonzero(z)
            return [(-d, len(nonzero), *np.column_stack([live[nonzero],z[nonzero]]).ravel().tolist())]
        self.branches+=1
        j=q[np.argmax(c[q])]
        i=int(free[j])
        left=np.delete(free,j)
        proof=[(i,)]
        proof+=self.node(use,left,live,depth+1)
        use[i]=1
        proof+=self.node(use,left,live[a.getrow(j).toarray()[0]==0],depth+1)
        use[i]=0
        return proof


def block(folder,i):
    name = folder/f"{i:03d}"
    base, pos, c, a, w = read(name.with_suffix('.paths'))
    s=Search(c,a,w)
    tree=s.node(np.zeros(len(c),dtype=np.int64),np.arange(len(c)),np.arange(len(w)),0)
    with name.with_suffix('.cert').open('w') as f:
        print(base+s.budget,len(s.plan),*s.plan,file=f)
        for line in tree:
            print(*line,file=f)
    print(i,len(c),len(w),base,s.lb+base,s.budget+base,s.budget-s.lb,s.nodes,s.depth,s.scale,len(s.plan),name.with_suffix('.cert').stat().st_size,sep=',',flush=True)


if __name__=='__main__':
    print("block,free,paths,base,lower,price,gap,nodes,depth,D,use,size")
    for i in range(int(sys.argv[2]) if len(sys.argv)>2 else 431):
        block(Path(sys.argv[1]),i)
