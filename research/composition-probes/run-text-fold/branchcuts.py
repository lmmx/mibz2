"""O2. Generate only branching prefix cuts by thresholded Weiner links."""
from bisect import bisect_right
from collections import defaultdict
from itertools import product
from fold import plain,runs
from halo import strips
from predict import classify


def branch(R,k,B,show=False):
    raw=[(s+d,t+d,s,c) for s,t,d,c in strips(R)]
    s=[x for x,_,_,_ in raw]
    n=raw[-1][1]
    def prepend(parts):
        groups=defaultdict(list)
        for l,r in parts:
            pos=bisect_right(s,l)-1
            seen=set()
            while l<r:
                a,b,t,c=raw[pos]
                q=t+l-a
                w=min(r,b)-l
                if c not in seen:
                    seen.add(c)
                    if groups[c]:assert groups[c][-1][1]==q
                    groups[c].append((q,q+w))
                else:
                    x,y=groups[c][-1]
                    assert y==q
                    groups[c][-1]=(x,y+w)
                pos+=1;l+=w
        return groups
    children=sorted(q[0]for q in prepend([(0,n)]).values())
    cuts={0,n}
    todo=[(b'',children)]
    while todo:
        w,v=todo.pop()
        if len(v)<2 or v[-1][1]-v[0][0]<=B or len(w)>=k:continue
        if show:print(w,v)
        for a,b in v[1:]:
            assert a not in cuts
            cuts.add(a)
        if len(w)+1<k:
            for c,z in prepend(v).items():
                todo.append((c+w,z))
    return sorted(cuts)


if __name__=='__main__':
    count=0
    for L,k,B in [(b'nnbaaa',4,1),(b'hbcaafaaaa',3,2),(b'aba',4,1)]:
        print(L,branch(runs(L),k,B,True))
    for q,lim in [(2,10),(3,7)]:
        for n in range(1,lim+1):
            for L in product(range(q),repeat=n):
                L=bytes(L);R=runs(L)
                # The first k symbols from each rotation, with no suffix array.
                psi=sorted(range(n),key=L.__getitem__)
                pref=[b'']*n
                for k in range(1,6):
                    pref=[bytes([L[x]])+pref[x]for x in psi]
                    assert sorted(pref)==pref
                    for B in [0,1,2,5]:
                        z=branch(R,k,B)
                        ref,_=classify(R,k,B)
                        assert ref==z,(R,k,B,z,ref)
                        direct=[0]
                        for j in range(1,n):
                            if pref[j]==pref[j-1]:continue
                            i=next(h for h in range(k)if pref[j][h]!=pref[j-1][h])
                            if sum(p.startswith(pref[j][:i])for p in pref)>B:
                                direct.append(j)
                        assert z==direct+[n]
                        count+=1
    print(count,'thresholded cut sets')
