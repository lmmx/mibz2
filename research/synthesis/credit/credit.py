"""Replay Seat D's service charges, with typed admission. Nothing is retimed."""
import collections,csv,gzip,hashlib,heapq,io,statistics as st,sys,tarfile
from pathlib import Path
root=Path(sys.argv[1])
sys.path.insert(0,str(root))
from cuts import prices,schedule
N=1724
test=[]
cases=[{k:int(v) for k,v in r.items()} for r in csv.DictReader(open('case.csv'))]
for x in cases:
    # symbol count including EOB at most 1,000, scanner may already
    # have read a large block. No actual decoded size in the predicate.
    small=x['selectors']<=20 and 0<x['n']<=65536 and x['tight_bound']<=32768
    test.append(small)
assert len(test)==431 and sum(test)==198
test*=4
def obligations(small,regular,extra,prior):
    # A release happens on ordered take, including the final block of a stream.
    big=[]
    out=[]
    for i,tiny in enumerate(small):
        cap=i-regular-extra
        if (not tiny or not prior) and len(big)>=regular:
            cap=max(cap,big[-regular])
        out.append(cap)
        if not tiny:big.append(i)
    return out
def replay(abc,small,w,k,prior=False,delta=0):
    ask=obligations(small,w,k,prior)
    issue=run=base=lo=hi=prefix=0
    free=[0]*8
    take=[];take_low=[]
    dead=0
    for i,((s,d,r),j) in enumerate(zip(abc,ask,strict=True)):
        if small[i]:s+=delta
        issue=max(issue,take_low[j] if j>=0 else 0)+s
        base=max(base,issue-prefix)
        prefix+=d/8
        u=max(issue+d,base+prefix,lo)
        take_low.append(u)
        lo=u+r
        wait=max(0,take[j]-run) if j>=0 else 0
        run+=wait+s
        dead+=wait
        done=max(free[0],run)+d
        heapq.heapreplace(free,done)
        u=max(hi,done)
        take.append(u)
        hi=u+r
        assert hi+0.0001>=lo
    return lo,hi,dead
def log(f):
    d=collections.defaultdict(list)
    for l in gzip.decompress(f.read()).decode().splitlines():
        t,k,i,ts,a,b=l.split()
        d[t].append([int(ts),k,int(i),int(a),int(b)])
    return {'timeline':[{'marks':v} for v in d.values()]}
def go():
    path=root/'ref.tar.gz'
    assert hashlib.sha256(path.read_bytes()).hexdigest()=='ad184b5bc363ae627a384d3855dbcf61efd41f1500c3c3819a0065d2f79dc560'
    out=csv.writer(sys.stdout,lineterminator='\n')
    out.writerow(['arm','w','round','mode','k','low','fifo','wait','saving'])
    with tarfile.open(path) as z:
        for w in (8,32):
            for a in ('C','T'):
                for r in range(13,17):
                    stem=f'run-20261212T172614Z/{r}-{a}{w}.gz'
                    sc,de,re,actual=prices(log(z.extractfile(stem)),w)
                    abc=list(zip(sc,de,re,strict=True))
                    lo,hi=schedule(sc,de,re,w)
                    assert all(i<=j for i,j in zip(lo,actual,strict=True))
                    assert replay(abc,test,w,0)[:2]==(lo[-1],hi[-1])
                    def emit(mode,k,t):
                        out.writerow([a,w,r,mode,k,*[f'{x/1e6:.6f}' for x in (*t,hi[-1]-t[1])]])
                    emit('base',0,replay(abc,test,w,0))
                    for k in (1,2,4,8,16,32):
                        x=replay(abc,test,w,k)
                        y=replay(abc,test,w,k,True)
                        b=replay(abc,test,w+k,0)
                        assert all(i>=j>=l for i,j,l in zip(x[:2],y[:2],b[:2]))
                        emit('side',k,x);emit('before',k,y);emit('full',k,b)
                    emit('delta500',8,replay(abc,test,w,8,False,500))
                    u=[j for j,p in zip(abc,test,strict=True) if not p]
                    emit('erase',0,replay(u,[False]*len(u),w,0))
if __name__=='__main__':go()
