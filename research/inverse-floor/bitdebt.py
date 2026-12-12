"""For the selected 48 pairs, how often must the high option be taken?"""
from keycheck import load
from collections import Counter,defaultdict
from restricted import prepare,height


def due(U,A,S):
    size,by,order,f,r=prepare(U,A,S)
    up=height(size,by,order,f)
    upper=[17-x for x in height(size,by,reversed(order),r)]
    first=set();last=set();which={}
    for k in S:
        a=max(up[i] for i in by[k])
        b=min(upper[i] for i in by[k])
        assert a>b
        for i in by[k]:
            if up[i]>b:last.add(i)
            if upper[i]<a:first.add(i)
            which[i]=k
    assert not first&last
    free=set(which)-first-last
    print('forced early',len(first),'late',len(last),'other',len(free))
    # A witness through the still shared early options. All
    # optional vertices previously charged get arbitrary times.
    excluded=set()
    def path():
        left=[1]*len(size)
        cause=[None]*len(size)
        for k in order:
            v=by[k]
            low,high=max(v,key=lambda i:((i not in last and i not in excluded),left[i])),max(v,key=lambda i:(i in last,left[i]))
            for i in v:
                j=i
                if k in S and i not in excluded:
                    x=high if i in last else low
                    if left[x]>left[i]:j=x
                for y in f[i]:
                    if left[j]+1>left[y]:
                        left[y]=left[j]+1;cause[y]=(i,j)
        y=max(range(len(left)),key=lambda i:left[i])
        if left[y]<=16:return None
        witness=[]
        while cause[y] is not None:
            i,x=cause[y];assert y in f[i]
            if x!=i:
                assert which[i]==which[x] and ((x in last)==(i in last))
                assert i not in excluded and x not in excluded
            witness.append((i,x))
            y=x
        supports=[]
        for start in range(len(witness)-15):
            # Only transitions strictly inside the sixteen edges.
            q=set()
            for i,x in witness[start:start+15]:
                if i!=x:q.update((i,x))
            q&=free
            assert q and not q&excluded
            supports.append(q)
        return min(supports,key=len)
    count=0
    while True:
        v=path()
        if not v:break
        count+=1;excluded.update(v)
        print('extra',len(v),sorted(which[i] for i in v))
    return len(last)+count


if __name__=='__main__':
    with open('binary16.schedule') as f:S={(int(a),int(b))for a,b,*_ in map(str.split,f)}
    print('minimum late bound',due(*load(0),S))
