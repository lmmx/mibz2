"""Branch on equal signatures. Every terminal produces a checkable integer dual."""
import sys
from collections import Counter

from bargain import solver,insert,np,HighsStatus,HighsModelStatus
from integral import readcuts


class Proof:
    def __init__(self,file,target,end):
        rows=self.rows=list(readcuts(file))
        if end:self.rows=rows=rows[:end]
        self.h=h=solver(max(max(a) for a,w in rows)+1)
        assert insert(h,rows)
        self.freq=Counter(x for a,b in rows for x in a)
        self.target=target
        self.wanted=0;self.maximum=0;self.heights=Counter()
        self.leaves=0;self.used=set()
        self.steps=0;self.solves=0

    def solve(self):
        self.solves+=1
        assert self.h.run()==HighsStatus.kOk
        status=self.h.getModelStatus()
        if status==HighsModelStatus.kInfeasible:return 10**8
        assert status==HighsModelStatus.kOptimal
        return self.h.getObjectiveValue()

    def leaf(self,on,off):
        if self.h.getModelStatus()==HighsModelStatus.kInfeasible:
            j=next(i for i,(r,b) in enumerate(self.rows) if all(k in off for k in r))
            self.used.add(j)
            return [(j,1)]
        sol=self.h.getSolution()
        y=np.rint(np.maximum(0.,np.array(sol.row_dual))*10**9).astype(np.int64)
        w=Counter();options=[];price=0
        for j in np.flatnonzero(y):
            row,_=self.rows[j]
            if not on.isdisjoint(row):continue
            options.append((int(j),int(y[j])))
            self.used.add(int(j));price+=int(y[j])
            for k in row:
                if k not in off:w[k]+=int(y[j])
        assert price>(self.target-1-len(on))*max(w.values(),default=0)
        return options

    def branch(self,on,off,probes=4):
        self.steps+=1
        v=self.solve();depth=len(on)+len(off)
        if self.steps<=3 or self.steps%50==0:
            print(self.steps,self.solves,'depth',depth,'val',v,'leaves',self.leaves,'used',len(self.used),'s',round(self.h.getRunTime(),3),flush=True)
        if v>self.target-1+1e-6:
            self.leaves+=1;self.heights[depth]+=1
            return self.leaf(on,off)
        h=self.h
        relax=np.array(h.getSolution().col_value)
        candidates=np.flatnonzero((relax>1e-6)&(relax<1-1e-6))
        assert len(candidates),('counterexample',v, np.flatnonzero(relax>.5))
        cols=sorted(candidates,key=lambda i:-(min(relax[i],1-relax[i])**.6 * (1+self.freq[i])**.4))
        if probes<=1:best=int(cols[0])
        else:
            best=None
            for i in map(int,cols[:probes]):
                h.changeColBounds(i,0.,0.);left=min(self.target-.99,self.solve())
                h.changeColBounds(i,1.,h.getInfinity());right=min(self.target-.99,self.solve())
                h.changeColBounds(i,0.,h.getInfinity())
                score=(max(1e-3,left-v)*max(1e-3,right-v),min(left,right),max(left,right))
                if best is None or score>top:top=score;best=i
                if min(left,right)>self.target-1+1e-6:break
        h.changeColBounds(best,0.,0.)
        l=self.branch(on,off|{best},probes)
        h.changeColBounds(best,1.,h.getInfinity())
        r=self.branch(on|{best},off,probes)
        h.changeColBounds(best,0.,h.getInfinity())
        return (best,l,r)

    def store(self,out,tree):
        import json
        print('solved',self.steps,self.solves,self.h.getRunTime(),len(self.used),self.heights)
        ids={k:i for i,k in enumerate(sorted(self.used))}
        def encode(t):
            if isinstance(t,tuple):return [t[0],encode(t[1]),encode(t[2])]
            return [[ids[i],c] for i,c in t]
        with open(out,'w') as f:
            json.dump([self.target,[self.rows[i] for i in sorted(self.used)],encode(tree)],f,separators=(',',':'))


if __name__=='__main__':
    file,target,end,probes,out=sys.argv[1:]
    p=Proof(file,int(target),int(end));t=p.branch(set(),set(),int(probes));p.store(out,t)
