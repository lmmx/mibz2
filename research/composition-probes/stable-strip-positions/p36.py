"""P36. Combined RLE1 events, without a dictionary body scan or either flagged-band list."""
from bisect import bisect_right
from collections import Counter
from itertools import accumulate
from pathlib import Path
import sys

import inventory,p11,p13,p30,p31,p33,p35
from profile import save,sha


def gaps(p,d,w,a,kind,s,stack):
    """kind 2/3 is a one-level filter, kind 4 keeps every resulting gap."""
    q=[(d,w,0)]
    while q:
        v,n,h=q.pop()
        while True:
            s["search"+str(kind)]+=1
            # A search per part, including the remainder at a split.
            length,u,more=next(p.ranges(v,n,1))
            assert 0<length<=n
            if length<n:
                q.append((v+length,n-length,h))
                stack[0]=max(stack[0],len(q))
                s["split"]+=1
            if not more:
                yield u,length,a,kind,h
                break
            if kind!=4:
                break
            h+=1
            assert h<=p.g.n
            v,n=u,length


def merged(g,b,thin):
    s=Counter(blocks=1,search2=0,search3=0,search4=0)
    p=p33.Projection(g,b)
    grouped,sources=p35.candidates(g)
    hull=p35.hulls(g,b,grouped,Counter())
    base=list(accumulate(thin,initial=0))
    stack=[0]
    packets=[]
    for j in (2,3,4):
        for x,end,a in sources[j]:
            if j<4:
                l,r=hull[a]["adjacent"]
                x,end=max(x,l),min(end,r)
            if x<end:
                packets.extend(gaps(p,x,end-x,a,j,s,stack))
    s["queries"]=s["search2"]+s["search3"]+s["search4"]
    s["positions"]=sum(n for _,n,_,_,_ in packets)
    s["ranges"]=len(packets)
    interior=Counter()
    suffix=[]
    raw=[]
    last=-1
    for k,n,a,j,h in packets:
        i=bisect_right(p.ends,k)
        for z in range(k,k+n):
            if z==p.ends[i]:
                i+=1
            assert i==bisect_right(p.ends,z)
            end,dst,code=b.bands[i]
            start=p.ends[i-1] if i else 0
            assert start<=z<end
            if last!=i:
                s["last_miss"]+=1
                last=i
            s["pieces"]+=z==k or z==start
            r=dst+z-start
            assert b.edges[r]>>b.bits==code
            if h:
                interior[z]+=1
                length=b.words[code][0]
                assert j==4 and length>=h+4
                raw.append((r,length-h,a))
            else:
                y=b.edges[r]&b.mask
                assert base[a]<=z<base[a+1] and b.queues[a][z-base[a]]==y
                s["same"]+=b.j1[a]<=y<b.j1[a+1]
                s["try"+str(j)]+=1
                event=p35.project(b,y,4-j,a)
                if event is not None:
                    suffix.append(event)
    s["repeated"]=sum(v-1 for v in interior.values())
    inside=p30.filter_hits(raw)
    s["overlap"]=len(raw)-len(inside)
    assert sorted(suffix)==sorted(b.more)
    assert inside==sorted(b.interior)
    # Independently test the ordered c queues, enumerating potential
    # J1 members here in place of the binary comparator in Q3.
    from bisect import bisect_left
    aa=[]
    for a,q in enumerate(b.queues):
        lo,hi=(bisect_left(q,u) for u in b.j1[a:a+2])
        for y in q[lo:hi]:
            event=p35.project(b,y,3,a)
            if event is not None:
                aa.append(event)
    assert aa==b.aa and sorted(aa+inside+suffix)==sorted(b.all)
    s.update(interior=len(inside),suffix=len(suffix),prefix=len(aa),hits=len(b.all))
    return s,stack[0]


def main(work,out):
    p3=p13.by_block("P3")
    ref=p13.by_block("P30/counts")
    trace=work/"p11.trace"
    assert sha(trace.read_bytes())==p13.table("P11/inputs")[0]["trace_sha256"]
    t=Counter()
    block=[]
    with trace.open("rb") as f:
        r=p11.Reader(f)
        for a,thin,thick,rows,strips in inventory.blocks(work/"stock.trace",217):
            ix=a["block"]
            g=p30.Map(rows,strips)
            g.t=[t for _,t,_,_ in strips]
            b=p11.Block(r,p3[ix])
            s,h=merged(g,b,thin)
            t.update(s)
            block.append((ix,s,h))
        assert not f.read(1)
    print(dict(t))
    high=max(h for i,s,h in block)
    print("max",high,{k:max(s[k] for i,s,h in block) for k in ("positions","queries","ranges","hits")})
    out.mkdir(exist_ok=False,parents=True)
    keys=sorted(t)
    save(out/"costs.tsv",["block","stack"]+keys,
         [[i,h]+[s[k] for k in keys] for i,s,h in block+[("total",t,high)]])
    cap=[]
    for lim in (64,128,256,512,1024,2048):
        ok=[(i,s) for i,s,h in block if h<=16 and s["positions"]<=4095 and s["queries"]<=lim]
        cap.append([lim,len(ok),sum(min(lim,s["queries"]) for i,s,h in block),
                    *[sum(s[k] for _,s in ok) for k in ("queries","positions","ranges","hits")],
                    *[sum(ref[i][k] for i,_ in ok) for k in ("scan_long","scan_long_bytes","scan_inline")]])
        print(*cap[-1])
    save(out/"limits.tsv","bound blocks spent done positions ranges hits long bytes inline".split(),cap)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
