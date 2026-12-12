"""CM6. Fractional mixing is a search aid only. Deliver whole-job witnesses."""
from collections import Counter
import itertools
import numpy as np
from scipy.optimize import linprog
from scipy.sparse import csr_matrix
from tolls import read
from densecut import rows
n=838826228
room=4114314000
options=[{} for _ in range(431)]
def register(a,name):
    i=a['i'];m=rows[3*i]['n'];s=a['cut'];w=a['work'];g=a['pieces']
    assert 4*(m-s)+8*a['m1']+24*a['m2']==w
    assert 0<=g<=min(s,m-s+1) and s<=m
    options[i][name]=(w,s,g)
for a in rows[::3]:
    i=a['i'];m=a['n']
    options[i]['keep']=(4*m+8*a['a']+24*a['b'],0,0)
    options[i]['omit']=(0,m,1)
for a in read('corridor'):
    if a['lambda']:register(a,'c'+str(a['lambda']))
prices={(a['lambda']//1024,a['toll']//1024):a['gain'] for a in read('islands_bound') if a['toll']%1024==0}
seen=Counter()
for a in read('pathpick'):
    j,k=a['lambda'],a['toll']
    register(a,f'p{j}_{k}');seen[j,k]+=a['gain']
assert len(seen)==56 and all(z==prices[key] for key,z in seen.items())
data=[]
for i,opt in enumerate(options):
    old=set()
    for j,r in opt.items():
        if r not in old:
            old.add(r);data.append((i,j,*r))
W,S,G=(np.array([x[k] for x in data],dtype=np.int64) for k in (2,3,4))
jobs=np.array([x[0] for x in data])
A=csr_matrix((np.ones(len(data)),(jobs,np.arange(len(data)))),shape=(431,len(data)))
def solve(kind,v,slack=0):
    goal=G if kind=='cap' else S
    constraints=np.vstack([W,S]) if kind=='cap' else np.vstack([W+G*v])
    ceiling=np.array([room,n*v//100] if kind=='cap' else [room],dtype=np.int64)
    res=linprog(goal,A_ub=constraints/1000,b_ub=(ceiling-slack)/1000,
        A_eq=A,b_eq=np.full(431,4.),bounds=(0,4),method='highs-ds')
    if not res.success:
        assert res.status==2,res.message
        return None
    q=np.floor(res.x+1e-7).astype(np.int64)
    c=4-(A@q).astype(np.int64)
    assert min(c)>=0 and sum(c)<=len(ceiling)
    idx=[np.flatnonzero(jobs==i) for i,freq in enumerate(c) for _ in range(freq)]
    allowed=ceiling-constraints@q
    choice=None
    for z in itertools.product(*idx):
        k=list(z)
        if (constraints[:,k].sum(axis=1)<=allowed).all():
            val=int(goal[k].sum())
            if choice is None or val<choice[0]:choice=val,k
    if choice is None:
        if slack>=1000000:return None
        return solve(kind,v,max(100,10*slack))
    for j in choice[1]:q[j]+=1
    assert all(A@q==4) and min(q)>=0
    assert (constraints@q<=ceiling).all()
    plan=[[] for _ in range(431)]
    for (i,j,*_),k in zip(data,q):plan[i].extend([j]*int(k))
    expected=(int(W@q),int(S@q),int(G@q))
    actual=tuple(sum(options[i][j][p] for i,group in enumerate(plan) for j in group) for p in range(3))
    assert expected==actual and all(len(y)==4 for y in plan)
    return actual,plan
if __name__=='__main__':
    with open('pathpick_choices.tsv','w') as f:
        print('kind\tvalue\twork\tcut\tpieces\tchoices',file=f)
        for kind,values in [('cap',[48,49,50,52,55,60,70,100]),('fee',[0,1,4,16,32,64,128,256,512,1024])]:
            print(kind,'value | work | cut | pieces | % erased | avg length | charged work')
            for v in values:
                q=solve(kind,v)
                if q is None:
                    print(v,'no witness in this pool');continue
                (w,s,g),p=q
                print(v,w,s,g,round(100*s/n,5),round(s/g,4),w+(kind=='fee')*g*v)
                print(kind,v,w,s,g,' '.join(','.join(t) for t in p),sep='\t',file=f)
