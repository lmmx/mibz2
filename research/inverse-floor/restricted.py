from collections import Counter,defaultdict
from keycheck import load


def prepare(U,A,S):
    # One vertex per immutable key or per flexible declaration.
    index={};n=[];by=defaultdict(list);ids=[]
    for i,k in enumerate(U):
        sig=(k,i if k in S else -1)
        j=index.setdefault(sig,len(index))
        if j==len(n):
            n.append(0);by[k].append(j)
        ids.append(j);n[j]+=1
    first=[set() for _ in n];last=[set() for _ in n]
    for i,j in A:
        a=ids[i];b=ids[j]
        first[a].add(b);last[b].add(a)
    order=sorted(by,reverse=True)
    return n,by,order,first,last


def height(n,by,order,adj,force=None):
    e=[1]*len(n)
    for k in order:
        for x in by[k]:
            if force:
                e[x]=min(h for h in force[k] if h>=e[x])
            for y in adj[x]:
                e[y]=max(e[y],e[x]+1)
    return e


def least(options):
    c=[]
    for b,a in sorted((b,a) for a,b in options):
        assert a<=b
        if not c or c[-1]<a:c.append(b)
    return c


def inspect(work,S,L):
    n,by,order,f,r=work
    a=height(n,by,order,f);b=height(n,by,reversed(order),r)
    print('joined nodes',len(n),'flexible',sum(x>1 for x in map(len,by.values())),'critical',sum(x+y==L+1 for x,y in zip(a,b)))
    out=[]
    for k in sorted(S):
        v=by[k]
        options=[(a[x],L+1-b[x]) for x in v]
        slots=least(options)
        out.append(len(slots))
        if len(slots)>2:print(k,len(v),len(slots),slots)
    print('independent windows',Counter(out))
    return a,b


if __name__=='__main__':
    with open('keys16.ub') as f:S={tuple(map(int,line.split())) for line in f}
    inspect(prepare(*load(0),S),S,16)
