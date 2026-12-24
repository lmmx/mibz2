"""Exact B-wide itinerary tables by samples or by two sparse orders."""
from bisect import bisect_right
from itertools import product
from fold import plain, runs


def strips(R):
    hist=[0]*257
    for c,w in R:
        hist[c+1]+=w
    for i in range(256):
        hist[i+1]+=hist[i]
    # The regular direction is Psi. All paths include their source letter.
    s=0
    for c,w in R:
        t=hist[c]
        hist[c]+=w
        yield t,t+w,s-t,bytes([c])
        s+=w


def sampled(R,B,top):
    n=sum(w for c,w in R)
    layer={}
    for z in strips(R):
        a,b,d,text=z
        if b-a>=B:
            for j in range((a+B-1)//B,(b-1)//B+1):
                layer[j]=z
    k=1
    while k<=top:
        yield sorted(set(layer.values()))
        nxt={}
        for j,(a,b,d,text) in layer.items():
            x=j*B+d
            for h in (x//B,x//B+1):
                if h not in layer:
                    continue
                lo,hi,t,tail=layer[h]
                if lo<=x<hi:
                    u,v=max(a,lo-d),min(b,hi-d)
                    if v-u>=B:
                        assert 0<=u<=j*B<v<=n
                        nxt[j]=(u,v,d+t,text+tail)
                    break
        layer=nxt
        k*=2


def zipped(R,B,top):
    layer=[r for r in strips(R) if r[1]-r[0]>=B]
    layer.sort()
    incoming=sorted(range(len(layer)),key=lambda i:layer[i][0]+layer[i][2])
    k=1
    while k<=top:
        yield layer
        left=[[] for _ in layer]
        right=[[] for _ in layer]
        j=0
        for i in incoming:
            a,b,d,text=layer[i]
            while j<len(layer) and layer[j][1]<=a+d:
                j+=1
            h=j
            while h<len(layer) and layer[h][0]<b+d:
                x,y,t,tail=layer[h]
                lo,hi=max(a,x-d),min(b,y-d)
                if hi-lo>=B:
                    node=(lo,hi,d+t,text+tail)
                    # Preserve the position needed when flattening the opposite order.
                    right[h].append((i,len(left[i])))
                    left[i].append(node)
                h+=1
        layer=[]
        bases=[]
        for a in left:
            bases.append(len(layer))
            layer.extend(a)
        incoming=[bases[i]+j for h in incoming for i,j in right[h]]
        assert sorted(layer)==layer
        assert incoming==sorted(range(len(layer)),key=lambda i:layer[i][0]+layer[i][2])
        k*=2


def invert(R,p,B=2,top=64):
    n=sum(w for c,w in R)
    if not 0<=p<n:
        raise ValueError('origPtr')
    layers=list(zipped(R,B,top))
    assert layers==list(sampled(R,B,top))
    index=[([x[0] for x in a],a) for a in [sorted(strips(R))]+layers]
    result=bytearray()
    while len(result)<n:
        for keys,pieces in reversed(index):
            j=bisect_right(keys,p)-1
            if j>=0 and p<pieces[j][1]:
                x,y,d,word=pieces[j]
                result+=word
                p+=d
                break
        else:
            raise AssertionError('missing cell')
    return bytes(result[:n])


if __name__=='__main__':
    for L,p,B in [(b'nnbaaa',3,2),(b'ccccaaaabbbb',1,3),
                  (b'abbbbbbbbaaaa',7,3),(b'baaaaaaaaa',0,3),(b'aba',1,2)]:
        print(L,p,B,list(zipped(runs(L),B,8)),invert(runs(L),p,B,8))
    tests=0
    for q,m in [(2,9),(3,7)]:
        for n in range(1,m+1):
            for seq in product(range(q),repeat=n):
                L=bytes(seq)
                for p in range(n):
                    ref=plain(L,p)
                    for B in (2,3,5):
                        got=invert(runs(L),p,B,16)
                        assert got==ref,(L,p,B,ref,got)
                        tests+=1
    print(tests,'comparisons')
