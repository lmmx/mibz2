"""P34. Cost positions projected from the last of three diagonal intersections."""
from bisect import bisect_left,bisect_right
from collections import Counter,defaultdict
from pathlib import Path
import sys

import inventory,p11,p13,p27,p30,p31
from profile import save,sha

LIMITS=(0,1,4,8,16,32,64,128,256,512,1024,2048,4096)


def bound(v,x,site,count,pred,lo=0,hi=None):
    if hi is None:
        hi=len(v)
    count[site]+=1
    l,h=lo,hi
    while l<h:
        mid=(l+h)//2
        pred[site+"_lt"](v[mid]<=x)
        count[site+"_cmp"]+=1
        if v[mid]<=x:
            l=mid+1
        else:
            h=mid
        pred[site+"_loop"](l<h)
    assert l==bisect_right(v,x)
    size=hi-lo
    if size:
        while size>1:
            half=size//2
            if v[lo+half]<=x:
                lo+=half
            size-=half
            count[site+"_select"]+=1
            pred[site+"_select_loop"](size>1)
        count[site+"_select"]+=1
        lo+=v[lo]<=x
    assert lo==l
    return l


def project(geom,d,w,c,s,pred,order,y,ruler,stack):
    # Head first. Only save the remainder at a split. No materialised tree.
    queue=[(d,w,0)]
    while queue:
        p,size,h=queue.pop()
        while True:
            i=bound(y,p,"strip",s,pred)
            k=p//1024
            j=bound(y,p,"coarse",s,pred,ruler[k],ruler[k+1])
            assert j==i
            pred["has_previous"](i>0)
            more=i>0 and p<y[i-1]+geom.w[order[i-1]]
            pred["thick"](more)
            if more:
                ix=order[i-1]
                length=min(size,y[i-1]+geom.w[ix]-p)
            else:
                length=min(size,(geom.n if i==len(y) else y[i])-p)
            assert length>0
            pred["split"](length!=size)
            if length<size:
                queue.append((p+length,size-length,h))
                stack[0]=max(stack[0],len(queue))
                s["splits"]+=1
            if not more:
                side=(geom.m-geom.n if i==len(y) else
                      geom.base[geom.c[order[i]]]+geom.t[order[i]]-y[i])
                if h:
                    s["ranges"]+=1
                    yield p+side,length,h,c
                else:
                    s["outside"]+=length
                    s["no_fourth"]+=1
                break
            if h==0:
                assert geom.c[ix]==c
            p=geom.x[ix]+p-y[i-1]
            h+=1
            size=length
            assert h<=geom.n
            s["advance"]+=1


def observed(g,b,seq,pred):
    c=Counter()
    records=p31.clipped(g,Counter())
    order=[i for ids in g.order for i in ids]
    y=[g.y[i] for i in order]
    g.base=[0]*256
    cum=0
    for i in range(256):
        g.base[i]=cum
        cum+=seq[i]
    assert cum==g.m
    ruler=[bisect_left(y,k) for k in range(0,g.n+1024,1024)]
    c["directory"]=len(ruler)
    stack=[0]
    terminal=[]
    ends=[e for e,_,_ in b.bands]
    for tag,item in p31.joins(records,Counter()):
        if tag!="triple":
            continue
        c["roots"]+=1
        d,w,a,*_=item
        terminal.extend(project(g,d,w,a,c,pred,order,y,ruler,stack))
    assert c["coarse"]==c["strip"]==c["roots"]+c["splits"]+c["advance"]
    c["blocks"]=1
    raw,pointwise=[],[]
    last=-1
    seen=set()
    for k,w,h,a in terminal:
        stop=k+w
        assert 0<=k<stop<=g.m
        # A single search per I interval then step through the ends.
        i=bound(ends,k,"span",c,pred)
        u=k
        while u<stop:
            end,dst,code=b.bands[i]
            first=0 if i==0 else ends[i-1]
            n=b.words[code][0]
            assert first<=u<end and n-h>=4
            c["pieces"]+=1
            length=min(end,stop)-u
            raw.extend((dst+j-first,n-h,a) for j in range(u,u+length))
            u+=length
            i+=1
        # One lookup per final count or reuse the previous band.
        for t in range(k,stop):
            assert (t,h) not in seen
            seen.add((t,h))
            i=bound(ends,t,"point",c,pred)
            pred["last_miss"](i!=last)
            if i!=last:
                assert i==bound(ends,t,"reuse",c,pred)
                last=i
            first=0 if i==0 else ends[i-1]
            _,dst,code=b.bands[i]
            c["hits"]+=1
            pointwise.append((dst+t-first,b.words[code][0]-h,a))
    assert raw==pointwise
    assert sorted(raw)==sorted(b.interior)
    return c,stack[0]


def main(work,out):
    p3=p13.by_block("P3")
    earlier=p13.by_block("P30/counts")
    trace=work/"p11.trace"
    assert sha(trace.read_bytes())==p13.table("P11/inputs")[0]["trace_sha256"]
    rows=[]
    pred=defaultdict(p27.Branch)
    t=Counter()
    with trace.open("rb") as f:
        src=p11.Reader(f)
        for r,thin,thick,freq,strips in inventory.blocks(work/"stock.trace",217):
            ix=r["block"]
            b=p11.Block(src,p3[ix])
            g=p30.Map(freq,strips)
            g.t=[t for _,t,_,_ in strips]
            c,high=observed(g,b,thin,pred)
            rows.append((ix,c,high))
            t.update(c)
        assert not f.read(1)
    assert t["hits"]==3875 and t["outside"]+t["hits"]==4438
    max_stack=max(h for _,_,h in rows)
    max_hits=max(c["hits"] for _,c,_ in rows)
    max_search=max(c["strip"] for _,c,_ in rows)
    print(dict(t))
    print("largest stack, hits, searches",max_stack,max_hits,max_search)
    out.mkdir(exist_ok=False,parents=True)
    keys=sorted(t)
    save(out/"visits.tsv",["block","stack"]+keys,
         [[i,h]+[c[k] for k in keys] for i,c,h in rows+[("total",t,max_stack)]])
    save(out/"branches.tsv","site visits scalar history".split(),
         [[k,p.n,p.scalar,p.gshare] for k,p in sorted(pred.items())])
    cap=[]
    for n in LIMITS:
        ok=[(i,c) for i,c,h in rows if h<=16 and c["hits"]<=4095 and c["strip"]<=n]
        cap.append([n,len(ok),sum(min(n,c["strip"]) for i,c,h in rows),
                    sum(c["strip"] for _,c in ok),sum(c["hits"] for _,c in ok),
                    *[sum(earlier[i][k] for i,_ in ok)
                      for k in ("scan_long","scan_long_bytes","scan_inline","scan_total_bytes")]])
        print(*cap[-1])
    save(out/"guards.tsv","limit blocks spent finished hits long bytes inline scan_bytes".split(),cap)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
