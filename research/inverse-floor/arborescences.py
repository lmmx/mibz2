"""Exact number of one-lap assignments from the blind open ports alone."""
import csv, itertools, math, random, statistics
def matrix(succ):
    n=(len(succ)-1)//2
    assert len(succ)==2*n+1 and sorted(succ)==list(range(2*n+1))
    a=[[0]*n for _ in range(n)]
    for j,k in enumerate(succ):
        if not j:continue
        i=(j-1)//2
        a[i][i]+=1
        if k:a[i][(k-1)//2]-=1
    return a
def determinant(a,check=False):
    n=len(a)
    if not n:return 1
    prev=1
    for i in range(n-1):
        row=a[i]
        p=row[i]
        # Principal cofactors are directed forests. A zero prefix
        # excludes any rooted spanning tree (restrict its selected arcs).
        if not p:return 0
        assert 0<p<=2**(i+1)
        for j in range(i+1,n):
            z=a[j]
            q=z[i]
            if not q and p==prev:continue
            for k in range(i+1,n):
                v=z[k]*p-q*row[k]
                if check:assert v%prev==0
                z[k]=v//prev
        prev=p
    return a[-1][-1]
def brute(succ):
    total=0
    for m in range(1<<((len(succ)-1)//2)):
        x=0
        for k in range(len(succ)):
            x=succ[x]
            if x==0:
                total+=int(k+1==len(succ));break
            if m>>((x-1)//2)&1:x=((x-1)^1)+1
    return total
def test():
    r=random.Random(0xd711)
    q=0
    for n in range(10):
        for _ in range(300):
            v=list(range(n*2+1));r.shuffle(v)
            assert determinant(matrix(v),True)==brute(v)
            q+=1
    for p in itertools.permutations(range(7)):
        assert determinant(matrix(p),True)==brute(p)
        q+=1
    print("exhaustive-assignment checks",q)
def audit():
    rows={}
    for t in csv.DictReader(open("circuits.tsv"),delimiter="\t"):
        s=[int(v) for v in t["successors"].split(',')]
        assert len(s)==193
        z=determinant(matrix(s))
        assert 2<=z<=2**96
        rows[int(t['block'])]=z
    assert len(rows)==233
    with open("volumes.tsv","w") as f:
        print("block","assignments","log2","ceil_div_2_32",sep="\t",file=f)
        for k,v in rows.items():print(k,v,math.log2(v),-(-v//(1<<32)),sep="\t",file=f)
    bits=list(map(math.log2,rows.values()))
    print("single-lap log2 range",min(bits),statistics.median(bits),max(bits))
    print("sum",sum(bits),"less 32 per block",sum(bits)-32*233)
    print("minimum number of completions",min(rows.values()))
    print("min largest class under 32-bit check",-(-min(rows.values())//(1<<32)))
    data=[{k:int(x) for k,x in t.items() if k!='selections'} for t in csv.DictReader(open("pivot.tsv"),delimiter="\t")]
    assert {d['block'] for d in data}==rows.keys()
    for k in data[0]:
        v=[d[k] for d in data]
        print(k,sum(v),min(v),statistics.median(v),max(v),sum(x!=0 for x in v))
if __name__=='__main__':test();audit()
