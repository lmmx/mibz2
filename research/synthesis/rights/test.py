"""Information needed at the admission point under a finite tag cap.
Replay the moving upper charge on the previous trace model. No new timings.
"""
import csv,itertools as it,math,sys,tarfile
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent.parent/'credit'))
# credit reads case.csv relative to its directory
import os
os.chdir(Path(__file__).resolve().parent.parent/'credit')
import credit as c

def need(b,w,h):
    return min(h-len(b),w-sum(b))
def suffix(b,k):
    seen=0;ans=[]
    for j,x in enumerate(b[::-1]):
        if not x and seen<k:
            ans.append(j);seen+=1
    return tuple(ans)
def reachable(b,w):
    # Last issue itself required a spare full permission.
    return sum(b[:-1])<w
def all_states(h,w):
    for n in range(h+1):
        ids={};pr={};total=0
        for b in it.product((0,1),repeat=n):
            if not reachable(b,w):continue
            total+=1
            sig=suffix(b,h-w)
            r=tuple(need(b[j:],w,h) for j in range(n+1))
            assert ids.setdefault(sig,r)==r
            assert pr.setdefault(r,sig)==sig
        yield n,total,len(ids)
for h in range(2,10):
    for w in range(1,h+1):
        for n,_,z in all_states(h,w):
            k=h-w
            if not k:m=1
            elif n<h:
                m=sum(math.comb(n,j)for j in range(max(n-w+1,0),min(k,n)+1))
                if n>=w:m+=math.comb(n-1,n-w)
            else:
                m=math.comb(h,k)-(math.comb(h-2,k-2)if k>=2 else 0)
            assert m==z,(h,w,n,m,z)
print('reachable and distinguishable')
for n,t,z in all_states(16,8):print(n,t,z,(z-1).bit_length())
a=[v['symbols']for v in c.cases]*4
b=[s>1024 for s in a]
assert b==[not v for v in c.test]
def charges(s):
    g=min(16,(s-1)//64)
    return ((g,16),(max(0,g-1),15),(min(960,max(0,s-1-64)),960))
def get(j):return [charges(s)[j][0]for s in a],charges(1)[j][1]
def asks(vals,B):
    t=0;out=[];acc=0
    for i,x in enumerate(vals):
        while i-t>=16 or acc>=8*B:
            acc-=vals[t];t+=1
        out.append(t-1);acc+=x
    return out
std=asks(b,1)
assert [max(-1,x)for x in c.obligations(c.test,8,8,False)]==std
print('kind live length residual max count inexact unsafe different-barrier')
for j in range(3):
    vals,B=get(j)
    assert all(x==B if h else 0<=x<B for x,h in zip(vals,b))
    for L in (15,16,31):
        err=fail=peak=total=0
        for i in range(len(vals)+1):
            acc=v=0
            for s in range(i-1,max(i-1-L,-1),-1):
                acc+=vals[s];v+=b[s]
                peak=max(peak,acc-v*B)
                err+=acc//B!=v;fail+=acc//B<v;total+=1
        dif=sum(x!=y for x,y in zip(std,asks(vals,B)))
        print(j,L,peak,total,err,fail,dif if L==15 else '-')
        assert not fail
        if j and L==15:assert not err and not dif
# Pressure-only observations, without recording the per-scan classification.
def run(abc,vals,B):
    import heapq
    free=[0]*8
    issue=reader=live=tests=held=peak=waits=0
    claim=0; batches=0;asked=set()
    t=0;starts=[];takes=[]
    for i,(s,d,r)in enumerate(abc):
        while True:
            while t<i and takes[t]<=issue:
                live-=vals[t];t+=1
            if claim or i-t<8:break
            if i-t<16:
                # The only query visible at this decision.
                tests+=1;asked.add(i)
                if live<8*B:
                    claim=min(16-i+t,8-live//B);batches+=1;break
                held+=1
            assert takes[t]>issue
            issue=takes[t];waits+=1
        claim=max(0,claim-1)
        starts.append(issue)
        issue+=s
        while t<i and takes[t]<=issue:
            live-=vals[t];t+=1
        live+=vals[i]
        peak=max(peak,sum(b[t:i+1]))
        done=max(free[0],issue)+d
        heapq.heapreplace(free,done)
        takes.append(max(reader,done));reader=takes[-1]+r
    assert peak<=8 and len(takes)==len(a)
    return starts,takes,(reader,tests,held,peak,waits,batches,len(asked))
def prices():
    root=Path(sys.argv[1])
    with tarfile.open(root/'ref.tar.gz') as z:
        for w in (8,32):
            for arm in ('C','T'):
                for r in range(13,17):
                    name=f'run-20261212T172614Z/{r}-{arm}{w}.gz'
                    sc,de,re,_=c.prices(c.log(z.extractfile(name)),w)
                    abc=list(zip(sc,de,re,strict=True))
                    ids=run(abc,b,1)
                    assert ids[2][0]==c.replay(abc,c.test,8,8)[1]
                    assert ids==run(abc,*get(1))==run(abc,*get(2))
                    early=run(abc,*get(0))
                    print(arm+str(w),r,*ids[2],early[2][0]-ids[2][0])
print('trace round finish_ns tests blocked_tests peak take_waits batches queried_starts extra_ns_untrimmed')
prices()
