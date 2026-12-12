"""Independent ordered-level checker. Only the original edge list is required."""
from collections import Counter,defaultdict
from keycheck import load
import json
import sys


def encode(base,name):
    from bargain import Screen
    s=Screen()
    with open(base+'.tree') as f:target,rows,tree=json.load(f)
    # Leaf is a sequence of [witness_index, weight]. Branch is
    # [[width,length], left, right] with both children nonempty.
    def convert(t):
        if isinstance(t[0],int):return [0,s.which[t[0]][:2],convert(t[1]),convert(t[2])]
        return [1,t]
    with open(name+'.tree','w') as f:
        json.dump([target,[[[s.which[i][:2] for i in a],b] for a,b in rows],convert(tree)],f,separators=(',',':'))
    s.close()
    with open(base+'.first') as src,open(name+'.schedule','w') as out:
        for row in src:print(*row.split()[:4],file=out)


def replay(name,U,A,L):
    with open(name+'.schedule') as f:
        S={(w,n):(x,y) for w,n,x,y in (map(int,a.split()) for a in f)}
    assert all(0<u<v<=L for u,v in S.values())
    adj=[[]for _ in U]
    for i,j in A:
        assert U[i][0]>U[j][0] and U[i][1]<=U[j][1]
        adj[i].append(j)
    by=defaultdict(list)
    for i,x in enumerate(U):by[x].append(i)
    assert S.keys()<=by.keys()
    # Offline scalar advice for the one-slot rows.
    earliest=[1]*len(U)
    table={}
    uses=Counter()
    for k in sorted(by,reverse=True):
        indices=by[k]
        table[k]=S.get(k,(max(earliest[i] for i in indices),))
        assert max(table[k])<=L
        for i in indices:
            t=min(t for t in table[k] if t>=earliest[i])
            earliest[i]=t
            uses[k,t]+=1
            for y in adj[i]:earliest[y]=max(earliest[y],t+1)
    assert all(earliest[x]<earliest[y] for x,y in A)
    assert all(uses[k,x] for k in S for x in S[k])
    # Closure order is declaration order within each block in this
    # graph. Consume no level assignments other than the above table.
    check=[1]*len(U)
    for i,k in enumerate(U):
        t=min(x for x in table[k] if x>=check[i])
        assert t==earliest[i]
        for y in adj[i]:
            assert i<y
            check[y]=max(check[y],t+1)
    print('keys',len(table),'two options',len(S),'height',max(earliest),
          'eligible',sum(len(by[k]) for k in S),'later',sum(uses[k,y] for k,(x,y) in S.items()))
    with open(name+'.tree') as f:target,rows,tree=json.load(f)
    assert len(S)==target
    checked=[]
    def hops(e):
        need={}
        for i,((_,x),(y,_)) in enumerate(zip(e,e[1:]),start=1):
            assert U[x]==U[y]
            if x!=y:
                assert U[x] not in need
                need[U[x]]=(i,x,y)
        return need
    twin=0
    for keys,indices in rows:
        assert len(indices) in (L,2*L) and all(0<=i<len(A) for i in indices)
        e=[A[i] for i in indices]
        first=hops(e[:L])
        want=set(first)
        have=set(map(tuple,keys))
        if len(e)==2*L:
            twin+=1
            second=hops(e[L:])
            want.update(second)
            [k]=want-have
            h,middle,x=first[k]
            a,y,other=second[k]
            assert x!=y and h<a and middle==other
            # First chain gives x <= h < middle, second gives
            # middle <= a < y, if every other key is uniform.
            want.remove(k)
        assert want==have and want and want&S.keys()
        checked.append(want)
    leaves=Counter()
    def visit(t,on,off):
        if t[0]==0:
            _,key,l,r=t;k=tuple(key)
            assert k not in on|off and k in by
            visit(l,on,off|{k});visit(r,on|{k},off)
            return
        assert t[0]==1
        _,packs=t
        cost=Counter();mass=0
        for j,p in packs:
            assert 0<=j<len(checked) and isinstance(p,int) and p>0
            need=checked[j]
            assert not (need&on)
            for x in need-off:cost[x]+=p
            mass+=p
        assert mass>(target-1-len(on))*max(cost.values(),default=0)
        leaves[len(on)+len(off)]+=1
    visit(tree,set(),set())
    print('lower',target,'witnesses',len(checked),'three levels forced',twin,
          'leaves',sum(leaves.values()),'depths',sorted(leaves.items()))


if __name__=='__main__':
    if len(sys.argv)>1:encode(sys.argv[1],'binary16')
    replay('binary16',*load(0),16)
