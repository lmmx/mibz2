"""P38. Measure stable F cursors at the 256 existing L-side boundaries."""
from collections import Counter, defaultdict
from itertools import accumulate
from pathlib import Path
import sys

import inventory,p11,p13,p27,p30,p31,p34,p35
from profile import save,sha


def cursor(g,thin,thick,s,pred):
    # Copy only the rank cursor algebra, independently of the node assignment.
    head=list(accumulate(thick,initial=0))
    base=list(accumulate(thin,initial=0))
    write=[h+(y<<32) for h,y in zip(head,g.f)]
    ids=[None]*head[-1]
    ranges=[]
    lo=b=0
    for i in range(len(g.c)+1):
        if i==len(g.c):
            x,stop,w,c=g.n,g.n+1,1,256
        else:
            x,stop,w,c=g.x[i],g.stop[i],g.w[i],g.c[i]
        prior=b
        while b<257 and g.f[b]<stop:
            if b:
                d=b-1
                high=write[d]&0xffffffff
                close=high+int(c==d and x<g.f[b])
                assert head[d]<=lo<=close<=head[b]
                pred["range_present"](lo<close)
                pred["right_match"](c==d)
                if c==d:
                    pred["right_clip"](x<g.f[b])
                s["extra_right"]+=int(c==d and x>=g.f[b])
                s["clip_right"]+=int(c==d and x<g.f[b])
                s["boundaries"]+=1
                if lo<close:
                    ranges.append((d,lo,close))
                    s["active"]+=1
            if b<256:
                lo=write[b]&0xffffffff
            b+=1
        if c==256:
            break
        yes=stop>g.f[c] and x<g.f[c+1]
        # Unsigned interval test using width-1 to include one-row overlaps.
        assert yes==(((stop-1-g.f[c])&0xffffffff)<g.f[c+1]-g.f[c]+w-1)
        possible=prior<=c+1<=b
        assert not yes or possible
        s["extra_window"]+=int(possible and not yes)
        pred["all"](yes)
        pred["window"](possible)
        pred["current"](b==c+1)
        addr=write[c]&0xffffffff
        y=(write[c]>>32)+g.t[i]
        assert y==g.y[i] and ids[addr] is None
        ids[addr]=(i,base[c]+g.t[i])
        write[c]+=1+(w<<32)
    assert b==257
    for c in range(256):
        assert write[c]&0xffffffff==head[c+1]
        assert (write[c]>>32)+thin[c]==g.f[c+1]
    x=mass=0
    for i,rank in ids:
        assert rank>=x
        s["positive_gap"]+=int(rank>x)
        assert g.y[i]==rank+mass
        mass+=g.w[i]
        x=rank
    assert mass==g.n-g.m and x<=g.m
    result=defaultdict(list)
    hull={}
    for c,l,r in ranges:
        for a in range(l,r):
            i=ids[a][0]
            u=max(g.x[i],g.f[c]) if a==l else g.x[i]
            v=min(g.stop[i],g.f[c+1]) if a==r-1 else g.stop[i]
            assert g.c[i]==c and g.f[c]<=u<v<=g.f[c+1]
            result[c].append((u,v,g.y[i]+u-g.x[i],c,i))
            s["records"]+=1
        left=g.f[c]
        right=g.f[c+1]
        pred["prev"](l!=head[c])
        pred["next"](r!=head[c+1])
        if l!=head[c]:
            p=ids[l-1][0]
            left=g.y[p]+g.w[p]
        if r!=head[c+1]:
            right=g.y[ids[r][0]]
        i=ids[l][0]
        j=ids[r-1][0]
        if g.x[i]<g.f[c]:
            left=g.y[i]+g.f[c]-g.x[i]
            s["clip_left"]+=1
        if g.stop[j]>g.f[c+1]:
            right=g.y[j]+g.f[c+1]-g.x[j]
        hull[c]=(left,right)
    # Alternative: two independent searches within each active strip slice.
    for c in range(256):
        pred["has_strip"](head[c]<head[c+1])
        if head[c]==head[c+1]:
            continue
        indices=[ids[k][0] for k in range(head[c],head[c+1])]
        l=p34.bound([g.stop[i] for i in indices],g.f[c],"ends",s,pred)
        r=p34.bound([g.x[i] for i in indices],g.f[c+1]-1,"start",s,pred)
        assert [i for i in indices[l:r]]==[a[-1] for a in result.get(c,())]
    return result,hull


def joins(d,name,pred,s):
    i=j=k=0
    n=len(d)
    while i<n and j<n:
        s[name+"_tests"]+=1
        x,e,y,c,ix=d[i]
        z,b,t,_,jx=d[j]
        stop=t+b-z
        l=max(x,t)
        r=min(e,stop)
        pred[name+"_advance"](e<=stop)
        pred[name+"_overlap"](l<r)
        if l<r:
            yield "pair",(l,r,c,ix,jx)
            a,f=l+y-x,r+y-x
            while k<n:
                s[name+"_third"]+=1
                xk,ek,_,_,kx=d[k]
                pred[name+"_later"](xk>=f)
                if xk>=f:
                    break
                u,v=max(a,xk),min(f,ek)
                pred[name+"_triple"](u<v)
                if u<v:
                    yield "triple",(u-y+x-t+z,v-u,c,kx,ix,jx)
                pred[name+"_covers"](ek>f)
                if ek>f:
                    break
                k+=1
                pred[name+"_kloop"](k<n)
        i+=e<=stop
        j+=stop<=e
        pred[name+"_loop"](i<n and j<n)


def main(work,out):
    p3=p13.by_block("P3")
    expected=p13.by_block("P31/joins")
    trace=work/"p11.trace"
    assert sha(trace.read_bytes())==p13.table("P11/inputs")[0]["trace_sha256"]
    total=Counter()
    pred=defaultdict(p27.Branch)
    rows=[]
    with trace.open("rb") as f:
        reader=p11.Reader(f)
        for r,thin,thick,freq,strips in inventory.blocks(work/"stock.trace",217):
            ix=r["block"]
            g=p30.Map(freq,strips)
            g.t=[t for _,t,_,_ in strips]
            b=p11.Block(reader,p3[ix])
            s=Counter(blocks=1,strips=len(strips))
            found,hull=cursor(g,thin,thick,s,pred)
            ref,sources=p35.candidates(g)
            assert found==ref
            verify=p35.hulls(g,b,ref,Counter())
            assert hull=={c:a["adjacent"] for c,a in verify.items()}
            records=[t for group in found.values() for t in group]
            all_ref=list(p31.joins(records,Counter()))
            assert list(joins(records,"global",pred,s))==all_ref
            assert [a for d in found.values() for a in joins(d,"local",pred,s)]==all_ref
            assert s["global_tests"]==expected[ix]["pairs_tested"]
            assert s["global_third"]==expected[ix]["third_tested"]
            for c,group in found.items():
                left,right=hull[c]
                for i,(u,v,y,_,ix0) in enumerate(group):
                    pred["within"](i+1<len(group))
                    pred["j2"](u<right and v>left)
                    s["candidate_j2"]+=u<right and v>left
            for u,v,c in sources[3]:
                left,right=hull[c]
                pred["j3"](u<right and v>left)
                s["candidate_j3"]+=u<right and v>left
            rows.append((ix,s))
            total.update(s)
        assert not f.read(1)
    print(dict(total))
    out.mkdir(exist_ok=False,parents=True)
    fields=sorted(total)
    save(out/"exposure.tsv",["block",*fields],
         [[i,*[s[k] for k in fields]] for i,s in rows+[("total",total)]])
    sites=[[k,v.n,v.scalar,v.gshare] for k,v in sorted(pred.items())]
    save(out/"branches.tsv",["site","visits","scalar","history"],sites)
    for row in sites:
        print(*row)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
