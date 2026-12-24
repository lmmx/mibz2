"""Direct dispatch from a packet number and a rank modulo M."""
from bisect import bisect_right
from itertools import product
from halo import strips,zipped
from fold import runs,plain


def instructions(R,p,B,M,top):
    n=sum(w for c,w in R)
    if not 0<=p<n:
        raise ValueError('origPtr')
    # Slow specification. Refine the action partition at source boundaries
    # of active levels and at output page boundaries, in that order.
    chosen=[]
    for layer in [list(strips(R))]+list(zipped(R,B,top)):
        chosen.extend(layer)
    cuts=sorted(set(q for a,b,d,w in chosen for q in (a,b)))
    chunks=[]
    for i,lo in enumerate(cuts[:-1]):
        a,b,d,w=max((z for z in chosen if z[0]<=lo<z[1]),key=lambda z:len(z[3]))
        while lo<cuts[i+1]:
            end=min(cuts[i+1],lo+M-(lo+d)%M)
            chunks.append((lo,end,lo+d,w))
            lo=end
    starts=[x[0] for x in chunks]
    code=[]
    for s,t,d,word in chunks:
        base=d-d%M
        j=bisect_right(starts,base)-1
        mask=0
        for y in starts[j+1:]:
            if y>=base+M:
                break
            mask|=1<<(y-base-1)
        code.append((j,(d-s)%M,mask,word))
    return code,(bisect_right(starts,p)-1,p%M)


def invert(R,p,B=32,M=16,top=16):
    code,(j,k)=instructions(R,p,B,M,top)
    n=sum(w for c,w in R)
    out=bytearray()
    while len(out)<n:
        base,delta,mask,word=code[j]
        out+=word
        k=(k+delta)%M
        j=base+(mask&((1<<k)-1)).bit_count()
    return bytes(out[:n])


if __name__=='__main__':
    for L,p in [(b'nnbaaa',3),(b'cccaaaaabbab',2),(b'baaaaaaaaa',5),(b'aba',1)]:
        print(L,p,instructions(runs(L),p,2,4,8),invert(runs(L),p,2,4,8))
    tests=0
    for q,m in [(2,9),(3,7)]:
        for n in range(1,m+1):
            for seq in product(range(q),repeat=n):
                L=bytes(seq)
                for p in range(n):
                    ref=plain(L,p)
                    for B,M in [(2,2),(3,4),(2,5),(32,16)]:
                        got=invert(runs(L),p,B,M)
                        assert got==ref,(L,p,B,M,ref,got)
                        tests+=1
    print(tests,'comparisons')
