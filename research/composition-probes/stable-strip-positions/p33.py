"""P33. Reach a retained start, a terminal ordinal, or the first endpoint reached."""
from bisect import bisect_right
from collections import Counter
from pathlib import Path
import sys

import inventory,p11,p13,p30
from profile import save,sha


class Projection:
    def __init__(self,g,b):
        self.g=g
        self.b=b
        self.ends=[e for e,_,_ in b.bands]
        self.order=[list(range(len(g.x))),[i for ids in g.order for i in ids]]
        self.start=[g.x,[g.y[i] for i in self.order[1]]]
        self.start=[v+[g.n] for v in self.start]
        self.thin=[]
        for start,order in zip(self.start,self.order):
            cum=0
            before=[]
            for p,i in enumerate(order):
                assert start[p]+g.w[i]<=start[p+1]
                before.append(start[p]-cum)
                cum+=g.w[i]
            assert g.n-cum==g.m
            self.thin.append(before+[g.m])

    def ranges(self,x,w,side):
        # The next thick strip supplies the thin rank of every gap by
        # subtraction. All following boundaries can be stepped locally.
        starts=self.start[side]
        i=bisect_right(starts,x)
        end=x+w
        while x<end:
            if i:
                k=self.order[side][i-1]
                high=starts[i-1]+self.g.w[k]
                if x<high:
                    y=(self.g.x if side else self.g.y)[k]+x-starts[i-1]
                    right=min(high,end)
                    yield right-x,y,True
                    x=right
                    if x==end:
                        break
            right=min(end,starts[i])
            if x<right:
                yield right-x,self.thin[side][i]-(starts[i]-x),False
                x=right
            i+=1
        assert x==end

    def finish(self,k,w,h,out,c,seen,stats):
        # The suffix still has h thick bytes plus the thin terminal.
        index=bisect_right(self.ends,k)
        while w:
            stop,dst,code=self.b.bands[index]
            first=self.ends[index-1] if index else 0
            assert first<=k<stop
            stay=min(stop-k,w)
            j=self.b.words[code][0]-1-h
            assert j>=4
            seen.add(index)
            stats["bands"]+=1
            for z in range(stay):
                row=dst+k-first+z
                assert self.b.edges[row]>>self.b.bits==code
                out.append((row,j,c))
            w-=stay
            k+=stay
            index+=1

    def solve(self,x,y,w,c,mode,seen):
        todo=[(x,y,w,0,0)]
        stats=Counter()
        out=[]
        while todo:
            x,y,width,d,h=todo.pop()
            assert width>0 and d+h<self.g.n
            side=int(mode=="I" or mode=="GI" and d>h or mode=="IG" and h<=d)
            stats["searches"]+=1
            z=0
            for size,point,more in self.ranges((x,y)[side],width,side):
                stats["segments"]+=1
                if more:
                    if side:
                        todo.append((x+z,point,size,d,h+1))
                    else:
                        todo.append((point,y+z,size,d+1,h))
                    stats["steps"]+=1
                    stats["point_steps"]+=size
                elif side:
                    stats["I"]+=1
                    self.finish(point,size,h,out,c,seen,stats)
                else:
                    stats["G"]+=1
                    out.extend((point+q,d+4,c) for q in range(size))
                z+=size
            assert z==width
        assert len(out)==w
        return sorted(out),stats


def main(work,out):
    p3=p13.by_block("P3")
    p30data=p13.by_block("P30/counts")
    trace=work/"p11.trace"
    assert sha(trace.read_bytes())==p13.table("P11/inputs")[0]["trace_sha256"]
    old=Counter()
    by=[]
    raw=[]
    costs=[]
    widths=Counter()
    with trace.open("rb") as f:
        r=p11.Reader(f)
        for a,thin,thick,rows,seq in inventory.blocks(work/"stock.trace",217):
            ix=a["block"]
            b=p11.Block(r,p3[ix])
            m=p30.Map(rows,seq)
            v=Projection(m,b)
            totals=Counter()
            seen={k:set() for k in ("G","I","GI","IG")}
            hits=[]
            chains=m.chains(Counter())
            for j,(x,y,w,c,path) in enumerate(chains,1):
                ranks={}
                stats={}
                for mode in seen:
                    ranks[mode],stats[mode]=v.solve(x,y,w,c,mode,seen[mode])
                    for what,n in stats[mode].items():
                        totals[mode+"_"+what]+=n
                g=ranks["G"]
                assert all(u==g for u in ranks.values())
                hits.extend(g)
                for dst,k,letter in g:
                    l=b.words[b.edges[dst]>>b.bits][0]
                    d,h=k-4,l-1-k
                    assert min(d,h)>=0
                    widths[d,h]+=1
                    totals["best_point"]+=min(d,h)
                totals["best_chain"]+=min(stats[k]["searches"] for k in ("G","I"))
                raw.append([ix,j,w,*[stats[k]["searches"] for k in seen]])
            assert sorted(hits)==sorted(b.interior)
            assert (totals["G_steps"],totals["G_point_steps"])==(
                    p30data[ix]["advances"],p30data[ix]["point_advances"])
            assert len(seen["I"])==p3[ix]["interior"],(ix,len(seen["I"]),p3[ix]["interior"])
            totals["witness"]=len(chains)
            totals["hits"]=len(hits)
            totals["flagged"]=len(seen["I"])
            totals["active"]=int(bool(hits))
            cheap=min(totals[k+"_searches"] for k in ("G","I"))
            race=min(totals[k+"_searches"] for k in ("GI","IG"))
            totals["best_block"]=cheap
            if hits:
                totals["race_behind"]+=int(race>max(totals[k+"_searches"] for k in ("G","I")))
                totals["race_ahead"]+=int(race<cheap)
                totals["I_cheaper"]+=int(totals["I_searches"]<totals["G_searches"])
            old.update(totals)
            by.append((ix,totals))
        assert not f.read(1)
    assert old["hits"]==3875 and old["flagged"]==189
    assert sum(k*v for (j,k),v in widths.items())==old["I_point_steps"]
    for mode in ("G","I","GI","IG"):
        key=mode+"_searches"
        for limit in [0,1,4,8,16,32,64,128,256,512,1024,2048,4096,1000000]:
            ids=[i for i,c in by if c[key]<=limit]
            costs.append([mode,limit,len(ids),sum(min(c[key],limit) for _,c in by),
                          sum(c[key] for _,c in by if c[key]<=limit),
                          *[sum(p30data[i][k] for i in ids)
                            for k in ("hits","scan_inline","scan_long","scan_long_bytes","scan_total_bytes")]])
    out.mkdir(parents=True,exist_ok=False)
    keys=sorted(old)
    save(out/"costs.tsv",["block"]+keys,[[i]+[c[k] for k in keys] for i,c in by+[("total",old)]])
    save(out/"chains.tsv","block sequence width G I GI IG".split(),raw)
    save(out/"depths.tsv","before after positions".split(),[[x,y,z] for (x,y),z in sorted(widths.items())])
    save(out/"limits.tsv","mode bound blocks spent finished hits inline long bytes all_bytes".split(),costs)
    print(dict(old))
    print("deepest",max(d for d,h in widths),max(h for d,h in widths))


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
