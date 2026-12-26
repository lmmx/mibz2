"""P35. Compare the suffix conditions before and after sealing, including j=4."""
from bisect import bisect_left,bisect_right
from collections import Counter,defaultdict
from itertools import accumulate
from pathlib import Path
import sys

import inventory,p11,p13,p30,p31,p33
from profile import save,sha

MODES=("all","outer","adjacent","raw")


def candidates(g):
    active=p31.clipped(g,Counter())
    grouped=defaultdict(list)
    rows={2:[],3:[],4:[]}
    for rec in active:
        x,end,y,c,i=rec
        grouped[c].append(rec)
        rows[2].append((x,end,c))
    for tag,item in p31.joins(active,Counter()):
        if tag=="pair":
            l,h,c,i,j=item
            rows[3].append((l-g.xy(j),h-g.xy(j),c))
        else:
            x,w,c,*_=item
            rows[4].append((x,x+w,c))
    for arr in rows.values():
        assert all(i[1]<=j[0] for i,j in zip(arr,arr[1:]))
    return grouped,rows


def lower(q,x,s):
    lo=0
    hi=len(q)
    s["lower"]+=1
    while lo<hi:
        mid=(lo+hi)//2
        s["lower_cmp"]+=1
        if q[mid]<x:
            lo=mid+1
        else:
            hi=mid
    return lo


def hulls(g,b,grouped,s):
    hull={}
    for c,v in grouped.items():
        a=v[0][-1]
        z=v[-1][-1]
        # All thick occurrences between first and last are diagonal.
        ids=g.order[c]
        left=bisect_left(ids,a)
        right=bisect_right(ids,z)
        assert ids[left:right]==[r[-1] for r in v]
        start,stop=g.f[c:c+2]
        lo=g.y[a]-g.t[a]+(v[0][0]-g.x[a])
        hi=g.y[z]-g.t[z]+(v[-1][1]-g.x[z])
        q=b.queues[c]
        l,r=(lower(q,x,s) for x in b.j1[c:c+2])
        if not q:
            s["no_thin"]+=1
        s["thin_self"]+=r-l
        s["no_thin_self"]+=l==r
        # Valid as a superinterval only for the thin rows in the hull.
        first=start if not left else g.y[ids[left-1]]+g.w[ids[left-1]]
        last=stop if right==len(ids) else g.y[ids[right]]
        if v[0][0]!=g.x[a]:
            first=v[0][2]
        if v[-1][1]!=g.stop[z]:
            last=v[-1][2]+v[-1][1]-v[-1][0]
        raw=(lo+l,hi+r)
        assert start<=first<=raw[0]<=raw[1]<=last<=stop
        assert lo<=raw[0]<=raw[1]<=hi+len(q)
        hull[c]=dict(all=(start,stop),raw=raw,outer=(lo,hi+len(q)),adjacent=(first,last))
        # All retained ranks inside the bucket are represented in q.
        assert b.j1[c]<=b.j1[c+1]
        for mode in MODES:
            u,vv=hull[c][mode]
            s[mode+"_hull"]+=vv-u
    return hull


def gather(p,x,end,s):
    # Search once per interval. Visit subsequent raw Y and I
    # boundaries with the local cursor, as in the P33 proof.
    s["searches"]+=1
    u=x
    for w,point,more in p.ranges(x,end-x,1):
        s["subranges"]+=1
        if not more:
            s["portions"]+=1
            s["positions"]+=w
            yield u,point,w
        u+=w
    assert u==end


def project(b,y,k,a):
    # Decide whether the prefix of the next k characters is all a.
    # k=0 projects to the successor itself. Prefix test and locate
    # on the same reading of the unedited dictionary.
    while True:
        e=b.edges[y]
        n,p=b.words[e>>b.bits]
        for j in range(min(n,k)):
            if p>>(8*j)&255!=a:
                return None
        if k<n:
            return (y,k,a)
        k-=n
        y=e&b.mask


def observe(b,g,thin,ix):
    p=p33.Projection(g,b)
    grouped,starts=candidates(g)
    s=Counter(blocks=1,letters=len(grouped),bands=len(b.suffix))
    hull=hulls(g,b,grouped,s)
    base=list(accumulate(thin,initial=0))
    assert base[-1]==g.m
    levels=bytearray(g.m)
    hits=[]
    seen=set()
    data=[]
    for j in (2,3,4):
        expected=None
        for mode in (MODES if j<4 else ("all",)):
            c=Counter()
            all_hits=[]
            for low,high,a in starts[j]:
                aa,bb=hull[a][mode]
                x=max(low,aa)
                end=min(high,bb)
                if x>=end:
                    continue
                c["intersections"]+=1
                for u,k,w in gather(p,x,end,c):
                    assert base[a]<=k<k+w<=base[a+1]
                    for z in range(w):
                        y=b.queues[a][k-base[a]+z]
                        same=b.j1[a]<=y<b.j1[a+1]
                        if j<4:
                            bound=hull[a]["raw"]
                            assert (bound[0]<=u+z<bound[1])==same
                            c["same"]+=same
                        if mode=="all":
                            assert levels[k+z]==(0 if j==2 else j-1)
                            levels[k+z]=j
                        hit=project(b,y,4-j,a)
                        if hit is not None:
                            all_hits.append(hit)
                            if mode=="all":
                                s["hit"+str(j)]+=1
                                hits.append([ix,j,k+z,y,*hit])
                                s["repeat_dst"]+=hit[0] in seen
                                seen.add(hit[0])
            if expected is None:
                expected=sorted(all_hits)
            assert sorted(all_hits)==expected
            c["hits"]=len(all_hits)
            data.append((j,mode,c))
    # This comparison checks even the locations that yield no hit.
    at=0
    flags=[]
    for j,(end,dst,_) in enumerate(b.bands):
        top=levels[at]
        assert levels[at:end]==bytes([top])*(end-at)
        if top:
            a=bisect_right(b.start,j)-1
            flags.append((dst,end-at,a,top))
        at=end
    assert flags==b.suffix and at==b.m
    assert sorted(tuple(t[-3:]) for t in hits)==sorted(b.more)
    return s,data,hits


def main(work,out):
    p3=p13.by_block("P3")
    trace=work/"p11.trace"
    assert sha(trace.read_bytes())==p13.table("P11/inputs")[0]["trace_sha256"]
    total=Counter()
    rows=[]
    hits=[]
    parts=defaultdict(Counter)
    detail=[]
    with trace.open("rb") as f:
        r=p11.Reader(f)
        for rec,thin,thick,rows_c,seq in inventory.blocks(work/"stock.trace",217):
            ix=rec["block"]
            b=p11.Block(r,p3[ix])
            g=p30.Map(rows_c,seq)
            g.t=[t for _,t,_,_ in seq]
            s,data,events=observe(b,g,thin,ix)
            rows.append((ix,s))
            total.update(s)
            for j,m,c in data:
                parts[j,m].update(c)
                detail.append((ix,j,m,c))
            hits.extend(events)
        assert not f.read(1)
    assert len(hits)==600 and total["bands"]==6330
    print(dict(total))
    out.mkdir(exist_ok=False,parents=True)
    keys=sorted(total)
    save(out/"blocks.tsv",["block"]+keys,
         [[i]+[s[k] for k in keys] for i,s in rows+[("total",total)]])
    keys="intersections searches subranges portions positions same hits".split()
    save(out/"hits.tsv","block suffix k successor row j letter".split(),hits)
    save(out/"joins.tsv",["block","length","bound"]+keys,
         [[i,j,m]+[c[k] for k in keys] for i,j,m,c in detail])
    totals=[[j,m]+[c[k] for k in keys] for (j,m),c in parts.items()]
    save(out/"summary.tsv",["length","bound"]+keys,totals)
    for line in totals:
        print(*line)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
