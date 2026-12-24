"""N. Interval return forest; route queues of ordered ranges along siblings."""
from bisect import bisect_right
from collections import deque,defaultdict,Counter
from itertools import product
from fold import runs,plain


def prepare(R,anchors,p):
    hist=Counter()
    for c,w in R:hist[c]+=w
    n=sum(hist.values())
    if not 0<=p<n:raise ValueError('origPtr')
    roots=[]
    for a,b in sorted([*anchors,(p,p+1)]):
        if not 0<=a<b<=n:raise ValueError('anchor')
        if roots and a<=roots[-1][1]:roots[-1]=(roots[-1][0],max(b,roots[-1][1]))
        else:roots.append((a,b))
    cuts=sorted({0,n,*(x for z in roots for x in z)})
    live={a for a,b in roots}
    acc=0
    for c,w in sorted(hist.items()):
        hist[c]=acc
        acc+=w
    table=[]
    x=0
    for c,w in R:
        if w<=0:raise ValueError('run')
        while w:
            t=hist[c]
            j=bisect_right(cuts,t)-1
            k=min(w,cuts[j+1]-t)
            table.append((x,x+k,t,c,j,cuts[j] in live))
            x+=k;hist[c]+=k;w-=k
    return n,roots,table


def construct(R,anchors,p,show=False):
    n,roots,actions=prepare(R,anchors,p)
    S=[v[0] for v in actions]
    stack=[(a,b,b'',deque([(a,b)])) for a,b in roots[::-1]]
    stat=Counter(roots=len(roots),m=sum(b-a for a,b in roots),actions=len(S),n=n)
    result=[]
    while stack:
        a,b,word,q=stack.pop()
        assert sum(r-l for l,r in q)==b-a
        stat['mass']+=b-a
        stat['I']+=1
        stat['same']+=a in S
        stat["used"]+=sum(a<=v<b for v in S)
        parts=[]
        ends={}
        x=a
        while x<b:
            s,t,y,c,j,terminal=actions[bisect_right(S,x)-1]
            y+=x-s
            w=min(t,b)-x
            k=(c,j)
            if k not in ends:ends[k]=[y,y,terminal]
            assert ends[k][1]==y
            ends[k][1]+=w
            parts.append((w,k))
            x+=w
        assert len(ends)==1 if len(parts)==1 else len(ends)>1
        stat['P']+=len(parts)
        stat['H']+=b-a-max(r-l for l,r,_ in ends.values())
        stat['D']+=b-a-max(w for w,k in parts)
        big=max(range(len(parts)),key=lambda i:parts[i][0])
        left=defaultdict(deque)
        right=defaultdict(deque)
        for i in [*range(big),*range(len(parts)-1,big,-1)]:
            w,k=parts[i]
            while w:
                stat['moves']+=1
                if i<big:
                    l,r=q.popleft()
                    h=min(w,r-l)
                    left[k].append((l,l+h))
                    if r-l>h:q.appendleft((l+h,r));stat['split']+=1
                else:
                    l,r=q.pop()
                    h=min(w,r-l)
                    right[k].appendleft((r-h,r))
                    if r-l>h:q.append((l,r-h));stat['split']+=1
                w-=h
        left[parts[big][1]].extend(q)
        if show:print('[%d,%d)'%(a,b),word,parts)
        for k,(l,r,terminal) in ends.items():
            c,j=k
            queues=left[k]
            queues.extend(right[k])
            assert sum(h-g for g,h in queues)==r-l
            text=bytes([c])+word
            if not terminal:
                stack.append((l,r,text,queues))
                continue
            stat['Z']+=1
            stat['tape']+=len(text)
            for g,h in queues:
                result.append((l,l+h-g,g,text))
                l+=h-g
    stat['ranges']=len(result)
    assert stat['ranges']==stat['split']+len(roots)
    assert stat['P']==stat['used']+stat['I']-stat['same']
    assert stat['Z']<=len(roots)+stat['P']-stat['I']
    assert sum((b-a)*len(w) for a,b,y,w in result)==stat['mass']<=n
    return sorted(result),stat


def decode(R,anchors,p,show=False):
    bands,stat=construct(R,anchors,p,show)
    if show:print('intervals',bands,dict(stat))
    keys=[b[0] for b in bands]
    buf=bytearray()
    q=p
    while len(buf)<stat['n']:
        a,b,y,w=bands[bisect_right(keys,q)-1]
        assert a<=q<b
        buf.extend(w);q+=y-a
    # Even with an uncovered cycle the marked cycle tiles the exact result.
    return bytes(buf[:stat['n']])


if __name__=='__main__':
    for L,p,A in [(b'nnbaaa',3,[(0,3)]),(b'hbcaafaaaa',4,[(0,4),(6,8)]),(b'aba',1,[(1,2)])]:
        print('L',L,p,A,decode(runs(L),A,p,True))
    total=0
    for q,limit in [(2,9),(3,7)]:
        for n in range(1,limit+1):
            for L in product(range(q),repeat=n):
                L=bytes(L)
                for p in range(n):
                    for A in ([],[(0,n)],[(i,i+1) for i in range(0,n,3)]):
                        assert decode(runs(L),A,p)==plain(L,p)
                        total+=1
    print(total,'ordered range forests')
