"""P30. Raw partial-LF certificates for interior hits, including overlap suppression."""
from bisect import bisect_right
from collections import Counter
from itertools import accumulate
from pathlib import Path
import sys

import inventory,p11,p13
from profile import save,sha


class Map:
    def __init__(self,rows,strips):
        self.f=list(accumulate(rows,initial=0))
        self.n=self.f[-1]
        self.x,self.y,self.w,self.c,self.mass=[],[],[],[],[0]
        self.order=[[] for _ in rows]
        self.ends=[[] for _ in rows]
        earlier=[0]*256
        for i,(x,t,w,c) in enumerate(strips):
            y=self.f[c]+earlier[c]+t
            assert y+w<=self.f[c+1]
            self.x.append(x)
            self.y.append(y)
            self.w.append(w)
            self.c.append(c)
            self.mass.append(self.mass[-1]+w)
            self.order[c].append(i)
            self.ends[c].append(y+w)
            earlier[c]+=w
        self.stop=[x+w for x,w in zip(self.x,self.w)]
        assert all(x<=y for x,y in zip(self.stop,self.x[1:]))
        self.m=self.n-self.mass[-1]

    def xy(self,i):
        return self.y[i]-self.x[i]

    def intersect(self,lo,hi,c):
        # Positive-width intersections with Y intervals of one letter.
        ids=self.order[c]
        j=bisect_right(self.ends[c],lo)
        while j<len(ids):
            i=ids[j]
            if self.y[i]>=hi:
                break
            yield i,max(lo,self.y[i]),min(hi,self.y[i]+self.w[i])
            j+=1

    def chains(self,stats):
        # (first F rank, current L coordinate, span, letter, strip sequence).
        # Only the first three need to be followed by another thick letter.
        seq=[]
        for i,c in enumerate(self.c):
            u=max(self.x[i],self.f[c])
            v=min(self.stop[i],self.f[c+1])
            if u<v:
                seq.append((u+self.xy(i),u,v-u,c,(i,)))
        stats.update(diagonal=len(seq),diagonal_rows=sum(k[2] for k in seq),
                     diagonal_letters=len({k[3] for k in seq}))
        stats["no_diagonal"]=int(not seq)
        for t in range(2,5):
            new=[]
            for v,u,w,c,path in seq:
                for j,lo,hi in self.intersect(u,u+w,c):
                    new.append((v+lo-u,lo-self.xy(j),hi-lo,c,(*path,j)))
            stats["chains"+str(t)]=len(new)
            stats["rows"+str(t)]=sum(k[2] for k in new)
            stats["no_chain"+str(t)]=int(not new)
            seq=new
        return seq

    def ranges(self,seq,stats):
        todo=[(v,v+w,0,c) for v,_,w,c,_ in seq]
        seen=set()
        while todo:
            src=todo.pop()
            assert src not in seen,"cycle on training capture"
            seen.add(src)
            lo,hi,d,c=src
            stats["searches"]+=1
            i=bisect_right(self.stop,lo)
            while lo<hi:
                stats["steps"]+=1
                if i==len(self.x) or lo<self.x[i]:
                    r=hi if i==len(self.x) else min(hi,self.x[i])
                    rank=lo-self.mass[i]
                    assert 0<=rank<self.m and rank+r-lo<=self.m
                    yield rank,r-lo,d+4,c
                else:
                    assert lo<self.stop[i]
                    r=min(hi,self.stop[i])
                    shift=self.xy(i)
                    todo.append((lo+shift,r+shift,d+1,c))
                    stats["advances"]+=1
                    stats["point_advances"]+=r-lo
                    i+=1
                assert lo<r
                lo=r

    def point(self,u,letter,path):
        # Independent pointwise check back through L, including the four
        # self letters. The constructor would not need this pass.
        r=u
        d=0
        while True:
            i=bisect_right(self.x,r)-1
            if i<0 or r>=self.stop[i]:
                assert d>=4
                return r-self.mass[i+1],d,letter
            if d<4:
                assert i==path[3-d] and self.c[i]==letter
            r+=self.xy(i)
            d+=1
            assert d<=self.n


def filter_hits(raw):
    output=[]
    for r,j,c in sorted(raw):
        if not output or output[-1][0]!=r or output[-1][1]+5<=j:
            output.append((r,j,c))
    return output


def observe(b,rows,strips,r,t):
    geom=Map(rows,strips)
    assert geom.m==b.m
    c=Counter(blocks=1,strips=len(strips),bands=r["bands"],interior=t["interior"])
    seq=geom.chains(c)
    ranges=list(geom.ranges(seq,c))
    c["ranges"]=len(ranges)
    by_row=sorted(geom.point(u+i,a,path) for v,u,w,a,path in seq for i in range(w))
    raw=sorted((dst+i,j,a) for dst,w,j,a in ranges for i in range(w))
    assert raw==by_row and len(raw)==len(set(raw))==c["rows4"]
    for row,j,a in raw:
        code=b.edges[row]>>b.bits
        assert j<b.words[code][0]
    filtered=filter_hits(raw)
    assert filtered==sorted(b.interior),(r["block"],filtered[:7],b.interior[:7])
    c["hits"]=len(filtered)
    c["overlap"]=len(raw)-len(filtered)
    c["raw_diff"]=int(raw!=filtered)
    c["rooted"]=int(bool(filtered))
    c["scan_inline"]=sum(5<=w<=16 for w,_ in b.words)
    c["scan_long"]=sum(16<w for w,_ in b.words)
    c["scan_long_bytes"]=sum(w for w,_ in b.words if 16<w)
    c["scan_total_bytes"]=sum(w for w,_ in b.words if w>=5)
    if not seq:
        for key in ("scan_inline","scan_long","scan_long_bytes","scan_total_bytes"):
            c["zero_"+key]=c[key]
    for j in (0,1,4,8,16,32,64,128,256):
        c["deeper"+str(j)]=sum(w for _,w,k,_ in ranges if k>j+4)
    return c,ranges


def main(work,out):
    old=p13.by_block("P3")
    trace=work/"p11.trace"
    assert sha(trace.read_bytes())==p13.table("P11/inputs")[0]["trace_sha256"]
    total=Counter()
    rows=[]
    depth=Counter()
    hits=[]
    with trace.open("rb") as f:
        place=p11.Reader(f)
        for r,thin,thick,counts,strips in inventory.blocks(work/"stock.trace",217):
            ix=r["block"]
            b=p11.Block(place,old[ix])
            c,ranges=observe(b,counts,strips,r,old[ix])
            for dst,w,j,a in ranges:
                depth[j-4]+=w
                hits.append([ix,dst,w,j,a])
            total.update(c)
            rows.append((ix,c))
        assert not f.read(1)
    assert total["blocks"]==117 and total["hits"]==3875
    out.mkdir(parents=True,exist_ok=False)
    keys=sorted(total)
    save(out/"counts.tsv",["block"]+keys,
         [[k]+[v[a] for a in keys] for k,v in rows+[("total",total)]])
    save(out/"depth.tsv",["before","occurrences"],sorted(depth.items()))
    save(out/"ranges.tsv","block retained_start span count_position letter".split(),hits)
    print(dict(total))
    print("maximum predecessor steps",max(depth))


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
