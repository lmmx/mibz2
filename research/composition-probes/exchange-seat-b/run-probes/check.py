"""Validate interval refinement and the constant-run indistinguishability family."""
from itertools import groupby,product

def raw_runs(s):
    start=0
    for c,items in groupby(s):
        stop=start+sum(1 for _ in items)
        yield start,stop,c
        start=stop

def extend(last, old):
    starts={c:sum(x<c for x in last) for c in set(last)}
    queues={c:[] for c in starts}
    k=0
    for a,b,c in raw_runs(last):
        x=a
        while x<b:
            lower,upper,path=old[k]
            assert lower<=x<upper
            width=min(b,upper)-x
            j=starts[c]
            queues[c].append((j,j+width,(x,)+tuple(v+x-lower for v in path)))
            starts[c]+=width
            x+=width
            if x==upper: k+=1
    return [cell for c in sorted(queues) for cell in queues[c]]

def psi(last):
    return sorted(range(len(last)),key=last.__getitem__)

def path_from(forward,q,n):
    path=[q]
    for _ in range(n):
        path.append(forward[path[-1]])
    return path

if __name__=='__main__':
    for n in range(6,257):
        a='b'*3+'a'+'b'*(n-5)+'a'
        b='ba'+'b'*(n-3)+'a'
        paths=[path_from(psi(s),1,n) for s in (a,b)]
        assert all(len(list(raw_runs(s)))==4 for s in (a,b))
        assert all(len(set(path[:-1]))==n and path[-1]==1 for path in paths)
        assert paths[0][:n-3]==paths[1][:n-3] and paths[0][n-3]!=paths[1][n-3]
        assert ['a' if x<2 else 'b' for x in paths[0]]!=['a' if x<2 else 'b' for x in paths[1]]
        one=[extend(s,[(0,n,())]) for s in (a,b)]
        assert one[0][1]==one[1][1]==(1,2,(n-1,))
        assert one[0][-1]!=one[1][-1]
    print('binary four-run pair and second interval probe checked for every n=6..256')
    counts=[0]*4
    for n in range(1,10):
        for letters in product('abc',repeat=n):
            last=''.join(letters)
            forward=psi(last)
            if len(set(path_from(forward,0,n-1)))!=n: continue
            r=len(list(raw_runs(last)))
            cells=[(0,n,())]
            for p in range(1,5):
                cells=extend(last,cells)
                assert len(cells)<=min(n,1+p*(r-1))
                for lo,hi,path in cells:
                    for x in range(lo,hi):
                        assert tuple(path_from(forward,x,p)[1:])==tuple(v+x-lo for v in path)
                counts[p-1]+=1
    print('primitive ternary columns through n=9 checked for p=1,2,3,4:',counts)
