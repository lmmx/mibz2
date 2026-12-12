"""Search for two compatible options per free key, with a majority default."""
from restricted import prepare,height,inspect,load
from collections import Counter
from scipy.optimize import milp,Bounds,LinearConstraint
from scipy.sparse import coo_array
import numpy as np
import sys


def cone(order,by,S,adj):
    reach=set()
    for k in order:
        if k in S:reach.update(by[k])
        for x in by[k]:
            if x in reach:reach.update(adj[x])
    return reach


class Model:
    def __init__(self):
        self.hi=[];self.lo=[];self.ints=[];self.cost=[]
        self.data=[];self.ii=[];self.jj=[];self.rhs=[]
    def var(self,lo=0,hi=1,integer=False,cost=0):
        v=len(self.lo);self.lo.append(lo);self.hi.append(hi)
        self.ints.append(int(integer));self.cost.append(cost)
        assert lo<=hi
        return v
    def le(self,terms,b):
        i=len(self.rhs);self.rhs.append(b)
        for c,x in terms:
            self.ii.append(i);self.jj.append(x);self.data.append(c)
    def solve(self):
        d,e=len(self.lo),len(self.rhs)
        mat=coo_array((np.array(self.data,dtype=float),(np.asarray(self.ii,np.int32),np.asarray(self.jj,np.int32))),shape=(e,d)).tocsc()
        print('program',d,e,sum(self.ints),flush=True)
        s=milp(self.cost,integrality=self.ints,bounds=Bounds(self.lo,self.hi),constraints=LinearConstraint(mat,-np.inf,self.rhs),options={'time_limit':60,'mip_rel_gap':0.0})
        print('solution',s.status,s.fun,s.message,flush=True)
        assert s.x is not None
        return np.rint(s.x).astype(int)


def fit(work,S,L,out,offline):
    n,by,order,f,r=work
    a,b=inspect(work,S,L)
    keep=cone(order,by,S,f)&cone(reversed(order),by,S,r)
    print('intersection',len(keep))
    high=[L+1-z for z in b]
    m=Model()
    t={i:m.var(a[i],high[i]) for i in sorted(keep)}
    for i in t:
        for j in f[i]:
            if j in t:m.le([(1,t[i]),(-1,t[j])],-1)
    options={};flag={};lb=0
    for k in sorted(S):
        v=by[k]
        x,y=min(a[i] for i in v),max(a[i] for i in v)
        p,q=min(high[i] for i in v),max(high[i] for i in v)
        assert p<y
        l=m.var(x,p);h=m.var(y,q)
        options[k]=(l,h)
        cost=Counter()
        for i in v:cost[a[i],high[i]]+=n[i]
        def cases():
            for lo in range(x,p+1):
                for hi in range(y,q+1):
                    early=late=0
                    for (s,u),freq in cost.items():
                        left=s<=lo<=u;right=s<=hi<=u
                        if not left and not right:break
                        late+=freq*int(not left);early+=freq*int(not right)
                    else:yield min(early,late)
        lb+=min(cases())
        pref=m.var(integer=True) if offline else None
        for i in v:
            # time(i) lies in {l,h}.
            y1=int(a[i]>p);y2=int(high[i]>=y)
            z=m.var(y1,y2,integer=True,cost=0 if offline else n[i])
            flag[i]=z
            m.le([(1,l),(-1,t[i])],0)
            m.le([(1,t[i]),(-1,h)],0)
            m.le([(1,t[i]),(-1,l),(x-q,z)],0)
            m.le([(1,h),(-1,t[i]),(q-x,z)],q-x)
            if offline:
                c=m.var(cost=n[i])
                m.le([(1,z),(-1,pref),(-1,c)],0)
                m.le([(-1,z),(1,pref),(-1,c)],0)
    print('sparse lower',lb,flush=True)
    sol=m.solve()
    # First replay the actual assigned levels on the collapsed graph,
    # recomputing every singleton from its immediate dependencies.
    level=[1]*len(n)
    close=[1]*len(n)
    saved=saved2=0
    for k in order:
        if k in S:
            u,v=map(int,sol[list(options[k])]);assert u<v
            c,d=Counter(),Counter()
        else:
            u=v=level[by[k][0]]
        for i in by[k]:
            if k in S:
                h=int(sol[t[i]])
                assert h==(v if sol[flag[i]] else u)
                assert level[i]<=h
                level[i]=h;c[h]+=1
                assert close[i]<=v
                close[i]=u if close[i]<=u else v
                d[close[i]]+=1
            else:
                # Fixed entries retain their precomputed times.
                assert close[i]<=u;close[i]=u
            assert close[i]<=level[i]<=L
            for j in f[i]:
                level[j]=max(level[j],level[i]+1);close[j]=max(close[j],close[i]+1)
        if k in S:
            saved+=min(c[u],c[v]);saved2+=min(d[u],d[v])
            assert c[u] and c[v] and d[u] and d[v]
            if out:print(*k,u,v,c[u],c[v],d[u],d[v],file=out)
    print('first legal vs assigned changes',saved2,saved,'peak',max(level),max(close))
    assert all(close[i]<close[j] and level[i]<level[j] for i in range(len(n)) for j in f[i])


if __name__=='__main__':
    with open(sys.argv[1]) as f:S={tuple(map(int,line.split()))for line in f}
    problem=prepare(*load(0),S)
    for offline in (True,False):
        with open(sys.argv[2]+('.opt' if offline else '.first'),'w') as f:fit(problem,S,16,f,offline)
