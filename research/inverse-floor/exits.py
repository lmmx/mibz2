"""Check routing capacity including the actual self-coupling in CM23."""
from collections import Counter
from fractions import Fraction as Q
from itertools import combinations, permutations
from math import factorial as fac, comb, log2, log, fsum
from pathlib import Path
import re

def forest(p,low,ends):
    """Take required path lengths ordered by external target."""
    n=len(p); q=len(ends)
    assert 0<=low<=q<n and sum(ends)==n
    good=Counter()
    for retained in combinations(range(n),n-q):
        choices=[i-n for i in range(low)]+list(retained)+[i-n for i in range(low,q)]
        pred={choices[v]:j for j,v in enumerate(p)}
        assert len(pred)==n
        lengths=[]
        for i in range(q):
            v=i-n;k=0
            while v in pred:
                v=pred[v]
                k+=1
                assert k<=n
            lengths.append(k)
        if sum(lengths)==n:good[tuple(lengths)]+=1
    return good

def ranks(address):
    order=sorted(address)
    assert len(set(address))==len(address)
    return tuple(order.index(x) for x in address)

def pinned():
    a=Path("cycle.tsv").read_text().splitlines()
    addr={int(i):int(j) for i,j in re.findall(r"(\d+) -> (\d+)",a[1])}
    assert len(addr)==7
    indices=sorted(addr); ext=sorted(set(addr.values())-addr.keys())
    pred={v:u for u,v in addr.items()}
    ends=[]
    for y in ext:
        x=y;n=0
        while x in pred:x=pred[x];n+=1
        ends.append(n)
    ends=tuple(ends)
    low=sum(x<indices[0] for x in ext)
    assert ends==(3,3,1) and low==2
    # A second, direct computation, permuting all 7 original nodes.
    digits=Counter()
    for perm in permutations(indices):
        label=dict(zip(perm,indices))
        digits[ranks([label.get(addr[x],addr[x]) for x in perm])]+=1
    print("pin",low,ends,"ordered endpoints",ext,"achievable",len(digits),"/",fac(7),"multiplicities",sorted(Counter(digits.values()).items()))
    fields=a[2:]+Path("numbering.log").read_text().splitlines()[1:]
    reported={int(a.split()[3]):int(a.split()[-1]) for a in fields}
    assert set(reported)=={1559,1623,1068,4027}
    for j,p in enumerate(permutations(range(7))):
        h=forest(p,low,ends)
        assert h[ends]==digits[p]
        if j in reported:
            assert h[ends]==reported[j]
            print("digit",j,p,"found",digits[p],"other or same profiles",sorted(h.items()))
    # Recover the actual marginal image of the low 30 bits on this line.
    # The 9! choice for the other group is unconstrained in isolation.
    m=1<<30;r=fac(7);l=fac(9);tail=r*l-m
    # Low rank j admits the canonical representation and, when j<tail, j+m.
    flags=[bool(digits[p]) for p in permutations(range(7))]
    def pair(j):return flags[j] or flags[(j+m)%r]
    def count(test,n):return (n//r)*sum(map(test,range(r)))+sum(map(test,range(n%r)))
    first=count(flags.__getitem__,m)
    both=first+count(pair,tail)-count(flags.__getitem__,tail)
    print("low bits reachable in isolated line",first,both,"of",m,"loss bits",log2(m/both))
    for v in [387799319,387799319+m]: assert not flags[v%r]
    # With ranges exchanged, the coupled digit is most significant.
    assert flags[387799255//l] and not flags[(387799255+m)//l]

def recurrence(d):
    u=[(Q(2,k+2) if k%2==0 else Q(0)) for k in range(d+1)]
    r=[Q(1)]
    for n in range(1,d+1):
        r.append(1-sum(u[j]*r[n-j] for j in range(1,n+1)))
        assert 0<=r[n]<=r[n-1]
    f=[Q(0)]+[r[i-1]-r[i] for i in range(1,d+1)]
    for n in range(1,d+1):
        assert u[n]==sum(f[j]*u[n-j] for j in range(1,n+1))
    return u,r,f

def at_length(n,u,r,f):
    first=[fac(n-1)*x for x in r[:n]]
    matched=first[:]
    hist=Counter()
    for k in range(1,n+1):
        hist[k]=sum(matched[i]*r[n-1-i] for i in range(n))
        matched=[sum(matched[i-j]*f[j] for j in range(1,i+1)) for i in range(n)]
    hist[0]=fac(n)-sum(first)
    assert sum(hist.values())==fac(n)==sum(k*v for k,v in hist.items())
    assert all(x.denominator==1 for x in first+list(hist.values()))
    assert sum(comb(k,2)*v for k,v in hist.items())==fac(n-1)*sum((n-i)*u[i] for i in range(1,n))
    return [int(v) for v in first],Counter({k:int(v) for k,v in hist.items() if v})

def explicit(p):
    n=len(p);ans=[]
    for h in range(n):
        slot=h
        for j in range(n):
            i=p[slot]
            if i==0:
                if j+1==n:ans.append(h)
                break
            slot=i-(i<=h)
        else:raise AssertionError("cannot enter a cycle")
    return ans

def brute(n,u,r,f):
    first,hist=at_length(n,u,r,f)
    actual=Counter();prev=[0]*n;two=Counter()
    pairs=Counter()
    for p in permutations(range(n)):
        H=explicit(p);actual[len(H)]+=1
        if H:prev[H[0]]+=1
        assert not H or all((x-H[0])%2==0 for x in H)
        for i,j in combinations(H,2):pairs[i,j]+=1
        blind=any(p[i]==i+1 and p[j]==j for i,j in combinations(range(n),2))
        if blind:assert not H
        two[blind]+=1
    for i,j in combinations(range(n),2):assert pairs[i,j]==u[j-i]*fac(n-1)
    assert prev==first and actual==hist
    print("brute",n,"two-test",two[True],"hist",sorted(actual.items()),"first",prev)

def run():
    pinned()
    u,r,f=recurrence(64)
    for n in range(1,10):brute(n,u,r,f)
    print("n total reachable fraction bit_loss cond_mean max_n")
    for n in list(range(1,17))+[24,32,48,64]:
        _,h=at_length(n,u,r,f)
        t=fac(n);z=t-h[0]
        print(n,t,z,round(z/t,8),round(log2(t/z),8),round(t/z,8),max(h))
    print("n reach_probability times_log_n via float recurrence")
    vals=[1.]
    for j in range(1,4096):
        vals.append(1-fsum(vals[j-i]/(i+1) for i in range(1,j+1)))
        if j<32:assert abs(float(r[2*j])-vals[-1])<1e-14
    for k in range(4,14):
        n=1<<k;z=2*fsum(vals[:n//2])/n
        print(n,z,z*log(n))
if __name__=="__main__":run()
