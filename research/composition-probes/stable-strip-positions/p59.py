"""P59. Differential checks of paper ordinal representations, not decoder exports."""
from collections import Counter
from pathlib import Path
import sys
import p5,p18,p53,p58
from inventory import blocks
from profile import save

def pack(raw,n,m,g,i):
    s=len(raw)
    c=Counter(cases=1,strips=s,gaps=len(g),rows=m)
    c["empty"]=int(not s)
    if s>21844:
        c["count_refused"]=1
        return c
    positions=[]
    x=0
    for p,strip in enumerate(raw):
        f=strip[0]
        assert x<=f and 0<=3*p<65536
        if x<f: positions.append((p,f-x,x,f))
        x=f+strip[2]
    ending=[(s,n-x,x,n)] if x<n else []
    want=[(z.seq,z.end-z.start,z.start,z.end) for z in g]
    assert positions+ending==want and sum(a[1] for a in want)==m
    t=[z.end-z.start for z in g+i]+[a[2] for a in raw]
    assert min(t)>0
    if not s or max(t)>32768:
        if s: c["width_refused"]=1
        return c
    assert max(x for x,_,_,_ in want)<=21844
    assert all(e<=900000 for _,_,_,e in want)
    c["ok"]=1
    c["body"]+=len(positions)
    c["trailing"]+=len(ending)
    old=-1
    peak=0
    for p,w,l,r in positions:
        delta=p-old
        assert delta>0
        peak=max(peak,delta)
        for k in (4,8,12):
            if delta>=(1<<k):
                c[f"over{k}"]+=1
                c[f"no{k}"]=1
            else:
                key=(delta<<20)|r
                y=key&1048575
                assert (old+(key>>20),w,y-w,y)==(p,w,l,r)
        pair=(r,(p<<16)|w)
        end,z=pair
        assert (z>>16,z&65535,end-(z&65535),end)==(p,w,l,r)
        old=p
    c["peak_delta"]=peak
    for stride in (1,3):
        # Speculative slot, committed by nonzero gap width.
        slots=[None]*s
        count=at=0
        for t,(right,_,width,_) in enumerate(raw):
            w=right-at
            assert t*stride<65536 and w<=32768 and count<=t
            slots[count]=((t*stride)<<16)|w
            count+=int(bool(w))
            at=right+width
        result=[]
        for z in slots[:count]:
            p=(z>>16)//stride
            assert p*stride==z>>16
            w=z&65535
            right=raw[p][0]
            result.append((p,w,right-w,right))
        assert result+ending==want
    def adj(t):
        left=raw[t-1][0]+raw[t-1][2] if t>0 else 0
        right=raw[t][0]
        return t,right-left,left,right
    ords=[t for t in range(s) if adj(t)[1]]
    assert [adj(t) for t in ords]+ending==want
    for k in (16,32,64):
        mask=[0]*((s+k-1)//k)
        for p in ords: mask[p//k]|=1<<(p%k)
        recovered=[]
        for j,z in enumerate(mask):
            while z:
                p=j*k+((z&-z).bit_length()-1)
                recovered.append(adj(p))
                z&=z-1
        assert recovered+ending==want
    return c

def compositions(n,m):
    if n==1:
        yield (m,)
        return
    for j in range(m+1):
        for rest in compositions(n-1,m-j): yield (j,*rest)

def source(gg,ii,widths,labels):
    s=len(widths)
    m=sum(gg)
    assert len(gg)==len(ii)==s+1 and m==sum(ii)
    xs,ys=[0]*s,[0]*s
    x=y=0
    for t,k in enumerate(sorted(range(s),key=labels.__getitem__)):
        xs[t]=x+gg[t]
        x=xs[t]+widths[t]
        ys[k]=y+ii[t]
        y=ys[k]+widths[k]
    n=m+sum(widths)
    assert x+gg[-1]==y+ii[-1]==n<=900000
    return list(zip(xs,ys,widths,labels)),n,m

def stale(g,i):
    # Counterexample only. The previous model reset its remembered start
    # whenever the other side advanced again without a new intersection.
    n=1+max(g[-1].end,i[-1].end)
    q=j=0
    u,v=g[q].start,i[j].start
    intervals=[]
    while q<len(g) or j<len(i):
        r=g[q].end if q<len(g) else n
        d=i[j].end if j<len(i) else n
        if d==r:
            if u<v: intervals.append(("G",u,v,q,j))
            if v<u: intervals.append(("I",v,u,q,j))
            intervals.append(("C",max(u,v),r,q,j))
        elif r<d:
            intervals.append(("C" if u==v else "G",u,r,q,j))
        else:
            intervals.append(("C" if u==v else "I",v,d,q,j))
        q+=int(r<=d)
        j+=int(d<=r)
        same=u==v
        u=d if d<r and same else g[q].start if q<len(g) else n
        v=r if r<d and same else i[j].start if j<len(i) else n
    return intervals

def main(w,out):
    allcounts=[]
    failures=[]
    def one(name,raw,n,m,b=None):
        g,i=[p18.gaps(raw,t,n,m) for t in range(2)]
        c=pack(raw,n,m,g,i)
        if name!="training" and raw:
            counts,_,_=p58.trace(raw,g,i,n,m)
            assert counts["S"]==len(raw)
            c["schedules"]=1
            if not failures:
                correct=list(p53.events(g,i,len(raw),"aligned"))
                bad=stale(g,i)
                if bad!=correct:
                    failures.append([name,b,repr(raw),n,m,repr(correct),repr(bad)])
        return c
    def collect(name,counts):
        total=Counter()
        peak=0
        for c in counts:
            total.update(c)
            peak=max(peak,c["peak_delta"])
        total["peak_delta"]=peak
        print(name,dict(total))
        allcounts.append((name,total))
    def original():
        for r,thin,_,v,sw in blocks(w/"stock.trace",217):
            raw,_=p5.endpoints(r,thin,v,sw)
            yield one("training",raw,r["n"],r["m"],r["block"])
    def tiny():
        for s in range(1,4):
            for m in range(1,6):
                for g in compositions(s+1,m):
                    for i in compositions(s+1,m):
                        for widths in ((16,)*s,tuple(range(16,16+s)),tuple(reversed(range(16,16+s)))):
                            for labels in ((0,)*s,tuple(range(s-1,-1,-1)),tuple([255,0]*s)[:s]):
                                yield one("tiny",*source(g,i,widths,labels))
    def limits():
        yield one("empty",*source([1],[1],[],[]))
        for s in (1,3,8,64,256,4095,4096,21844):
            none=[0]*s
            last=none+[7]
            first=[7]+none
            for g,i in ((last,first),(first,last),(last,last),([2]+none[1:]+[5],first)):
                yield one("limit",*source(g,i,[16]*s,[0]*s))
            if s>=3:
                late=none[:-1]+[7,0]
                yield one("limit",*source(late,first,[16]*s,[0]*s))
        for k in (32768,32769,65535,65536):
            yield one("width",*source([k,0],[0,k],[16],[1]))
            yield one("width",*source([1,0],[0,1],[k],[1]))
        g=[1]+[0]*21845
        raw,n,m=source(g,g,[16]*21845,[1]*21845)
        axes=[p18.gaps(raw,t,n,m) for t in range(2)]
        yield pack(raw,n,m,*axes)
    # A nontrivial intervening gap before a second trim needs more
    # available mass than the tiny width-16 panel.
    def multiple():
        for q in (0,1,5,11):
            short=[1,1,1,128]
            long=[128,1,1,1]
            for g,i in ((short,long),(long,short)):
                yield one("multiple",*source(g,i,[16,17+q,16],[0,1,0]))
    collect("training",original())
    collect("tiny",tiny())
    collect("multiple",multiple())
    collect("limits",limits())
    assert failures and allcounts[0][1]["ok"]==117
    out.mkdir(parents=True)
    fields=sorted(set(k for _,s in allcounts for k in s))
    save(out/"counts.tsv",["panel",*fields],[[t,*[s[k] for k in fields]] for t,s in allcounts])
    save(out/"counterexample.tsv","panel number triples n m correct reset".split(),failures)

if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
