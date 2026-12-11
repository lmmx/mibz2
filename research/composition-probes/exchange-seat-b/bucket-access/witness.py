"""Look for a two-column certificate of the n=12, six-call obstruction."""
from collections import deque
from itertools import combinations
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]/'ternary-bucket-reachability'))
from check import prepare


def distance(first, a, b, primary):
    # Every eligible lookup has a chain of offers starting at the primary.
    # While replies agree, the shortest such chain to a differing reply is an
    # exact distinguishing path. Inferring the output is allowed at either leaf.
    paths = deque([(primary, (primary,))])
    visited = {primary}
    while paths:
        x, path = paths.popleft()
        if a[x] != b[x]:
            return path
        lo, hi, start = a[x]
        nxt = hi if hi < len(first) and first[hi]==first[lo] else first.index(first[lo])
        for y in [nxt, *range(start,start+hi-lo)]:
            if y not in visited:
                visited.add(y)
                paths.append((y, path+(y,)))
    raise AssertionError('valid marked columns must be distinguishable')


def main():
    first = 'aabbbbbbcccc'
    candidates = []
    for a in combinations(range(12),2):
        for c in combinations([x for x in range(12) if x not in a],4):
            last = ''.join('a' if x in a else 'c' if x in c else 'b' for x in range(12))
            data = prepare(last)
            if data and tuple(data[2][z] for z in 'abc')==(2,4,2):
                candidates.append((last,data[1],data[3][0]))
    assert len(candidates)==86
    length = 0
    for (x,a,wx),(y,b,wy) in combinations(candidates,2):
        path = distance(first,a,b,0)
        if len(path)>length:
            length = len(path)
            result = (x,wx,y,wy,path)
    print('size',len(candidates),'maximum pair distance',length)
    print(*result)
    x,_,y,_,path=result
    a,b=prepare(x)[1],prepare(y)[1]
    # Expose all ranks reachable after each depth on the two common transcripts.
    frontier={0}
    for depth in range(1,length+1):
        print(depth,sorted(frontier),[(i,a[i],b[i]) for i in sorted(frontier) if a[i]!=b[i]])
        if depth<length:
            new=set(frontier)
            for i in frontier:
                lo,hi,t=a[i]
                assert a[i]==b[i]
                new.update(range(t,t+hi-lo))
                new.add(hi if hi<len(first) and first[hi]==first[lo] else first.index(first[lo]))
            frontier=new


if __name__ == '__main__':
    main()
