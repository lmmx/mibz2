"""Equation dictionary LZ. No output positions or previous block, only completed rays."""
from collections import Counter
from bisect import bisect_left, bisect_right, insort
from itertools import product
from fold import runs,plain
from ray import ray


def build(R,p,rev=False,nearest=True):
    n=sum(w for c,w in R)
    if not 0<=p<n:
        raise ValueError('origPtr')
    hist=[0]*257
    for c,w in R:
        hist[c+1]+=w
    for i in range(256):
        hist[i+1]+=hist[i]
    s=0
    wide=[]
    terms=[]
    for c,w in R:
        t=hist[c]
        hist[c]+=w
        x,y=(t,s) if rev else (s,t)
        if w==1:
            terms.append((x,y,c))
        else:
            wide.append((x,y,w,c))
        s+=w
    if not terms:
        return None
    terms.sort()
    mark=None
    labels=[None]*len(terms)
    for k,j in enumerate(sorted(range(len(terms)),key=lambda i:terms[i][1])):
        x,_,c=terms[j]
        labels[j]=(c,k)
        if x==p:
            mark=(True,j,0)

    def gaps(side):
        x=d=0
        for y,w in sorted([(a[side],a[2]) for a in wide]+[(n,0)]):
            if x<y:
                yield x,d,y-x,None
                d+=y-x
            x=y+w

    wires=sorted(wide+list(gaps(0)))
    starts=[x[0] for x in wires]
    donors=[[] for _ in wires]
    atlas=[]
    eqs=[]
    stats=Counter()
    mass=len(terms)
    for start,ordinal,width,_ in gaps(1):
        j=0
        while j<width:
            q=start+j
            limit=width-j
            path=[]
            while True:
                i=bisect_right(starts,q)-1
                x,y,w,c=wires[i]
                if c is None:
                    limit=min(limit,x+w-q)
                    dst=y+q-x
                    break
                cand=donors[i]
                k=bisect_left(cand,(q,))
                ids=cand[max(0,k-1):k+1] if nearest else cand
                best=[]
                for point,e,o in ids:
                    delta=q-point
                    copied=[]
                    for r,row in atlas[e][o:]:
                        stats['checks']+=1
                        a,_,h,_=wires[r]
                        if not a<=row+delta<a+h:
                            break
                        copied.append((r,row+delta))
                    if len(copied)>len(best):
                        best=copied
                if best:
                    stats['copy']+=1
                else:
                    stats['literal']+=1
                    best=[(i,q)]
                for r,row in best:
                    a,b,h,_=wires[r]
                    limit=min(limit,a+h-row)
                    path.append((r,row))
                    q=b+row-a
                if len(path)>n:
                    return None
            word=bytes(wires[r][3] for r,_ in path)
            eqs.append((ordinal+j,dst,limit,word))
            for o,(r,row) in enumerate(path):
                if row<=p<row+limit:
                    mark=(False,ordinal+j+p-row,o)
                insort(donors[r],(row,len(atlas),o))
                stats['insert']+=1
            atlas.append(path)
            mass+=limit*len(path)
            j+=limit
    if mass!=n or mark is None:
        return None
    return labels,eqs,mark,stats


if __name__=='__main__':
    tests=0
    for L,p in [(b'nnbaaa',3),(b'baaaaaaa',4),(b'aabbca',1),(b'cccaaaaabbab',2)]:
        print(L,p,build(runs(L),p))
    for q,limit in [(2,9),(3,7)]:
        for n in range(1,limit+1):
            for tup in product(range(q),repeat=n):
                L=bytes(tup)
                for p in range(n):
                    for rev in (False,True):
                        g=build(runs(L),p,rev)
                        brute=build(runs(L),p,rev,False)
                        ref=ray(runs(L),p,rev)
                        if ref is None:
                            assert g is None and brute is None
                        else:
                            assert g[:3]==brute[:3]==ref[:3]
                            assert g[3]['copy']==brute[3]['copy']
                        tests+=1
    print(tests,'comparisons')
