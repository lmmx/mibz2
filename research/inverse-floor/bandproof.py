"""Simple integer packing bounds on related timing budgets."""
from keycheck import load
from collections import defaultdict,Counter


def check(name,mode,L):
    U,A=load(mode)
    with open(name+'.ub') as f:S={tuple(map(int,row.split()))for row in f}
    adj=[[]for _ in U];by=defaultdict(list)
    for i,j in A:
        assert U[i][0]>U[j][0];adj[i].append(j)
    for i,k in enumerate(U):by[k].append(i)
    t=[1]*len(U)
    for k in sorted(by,reverse=True):
        x=by[k]
        if k not in S:
            v=max(t[i] for i in x)
            for i in x:t[i]=v
        for i in x:
            for j in adj[i]:t[j]=max(t[j],t[i]+1)
    assert max(t)<=L
    assert all(t[i]<t[j] for i,j in A)
    cost=Counter();total=num=0
    with open(name+'.lb') as f:
        for row in f:
            w,*a=map(int,row.split());assert len(a)==L and w>0
            assert all(0<=i<len(A) for i in a)
            e=[A[i] for i in a];need=set()
            for (_,x),(y,_) in zip(e,e[1:]):
                assert U[x]==U[y]
                if x!=y:need.add(U[x])
            assert need&S
            for k in need:cost[k]+=w
            total+=w;num+=1
    mx=max(cost.values())
    print(name,'rows',num,'weight',total,'cap',mx,'min',(total-1)//mx+1,'max',len(S))


if __name__=='__main__':
    check('marked11',0,11)
    check('common16',3,16)
