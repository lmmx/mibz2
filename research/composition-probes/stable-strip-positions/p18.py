"""Remove disjoint terminal ranges on paper. No decoder or clocks."""
from bisect import bisect_right
from collections import Counter, defaultdict
import csv
import hashlib
from itertools import accumulate
from pathlib import Path
import sys
from typing import NamedTuple

from inventory import blocks
import p5
from profile import save

HERE=Path(__file__).resolve().parent


class Gap(NamedTuple):
    start:int
    end:int
    dest:int  # start on the other axis, in [-m,0)
    seq:int  # number of preceding strips on this axis
    emit:int  # L-order strip that closed this gap
    interior:bool


def gaps(raw,axis,n,m):
    order=sorted(range(len(raw)),key=lambda i:raw[i][axis])
    cursor,terminal=0,-m
    out=[]
    for seq,i in enumerate(order+[len(raw)]):
        start=n if i==len(raw) else raw[i][axis]
        if cursor<start:
            internal=(0<seq<len(raw) and raw[order[seq-1]][3]==raw[i][3])
            out.append(Gap(cursor,start,terminal,seq,i,internal))
            terminal+=start-cursor
        assert cursor<=start
        cursor=start+(raw[i][2] if i<len(raw) else 0)
    assert cursor==n and terminal==0
    return out


def intersect(G,I):
    hits=[]
    a=b=0
    while a<len(G) and b<len(I):
        g,i=G[a],I[b]
        lo=max(g.start,i.start)
        hi=min(g.end,i.end)
        if lo<hi:
            exact=g.start==i.start and g.end==i.end
            hits.append((lo,hi,a,b,exact))
        a+=int(g.end<=i.end)
        b+=int(i.end<=g.end)
    return hits


def addressability(raw,G,I,hits,runs):
    es={(x,x+w) for x,_,w,_ in raw} & {(y,y+w) for _,y,w,_ in raw}
    start={lo:hi for lo,hi in es}
    end={b:a for a,b in es}
    c=Counter(positive_G=len(G),positive_I=len(I),thick=len(raw),
              all_gi=len(hits),all_rows=sum(h-l for l,h,*_ in hits))
    c["short"]=sum(w<16 for x,y,w,a in raw)
    lo11={(g.end>>4)&2047:k for k,g in enumerate(G)}
    coarse={g.end>>10:k for k,g in enumerate(G)}
    prev=None
    last_run=0
    delta=offset=0
    for lo,hi,u,v,match in hits:
        if not match:
            continue
        g,i=G[u],I[v]
        c["match"]+=1
        c["rows"]+=hi-lo
        c["left"]+=lo in end
        c["right"]+=hi in start
        c["one_or_both"]+=lo in end or hi in start
        c["both"]+=lo in end and hi in start
        if prev is not None and start.get(prev)==lo:
            last_run+=1
        else:
            if last_run:
                runs[last_run]+=1
            last_run=1
        prev=hi
        # An oracle updates these two offsets after every exact gap.
        c["same_gap_index"]+=u==v
        c["same_strip_index"]+=g.seq==i.seq
        c["repeat_gap"]+=u-v==delta
        c["repeat_strip"]+=g.seq-i.seq==offset
        c["near_gap"]+=abs(u-v-delta)<=1
        c["near_strip"]+=abs(g.seq-i.seq-offset)<=1
        delta,offset=u-v,g.seq-i.seq
        c["end2048"]+=lo11[(hi>>4)&2047]==u
        c["end1024rows"]+=coarse[hi>>10]==u
        c["interior"]+=i.interior
        c["G_already"]+=i.interior and g.emit<=i.emit
        c["I_already"]+=i.interior and g.emit>i.emit
        c["simultaneous"]+=i.interior and g.emit==i.emit
    if last_run:
        runs[last_run]+=1
    assert c["interior"]==c["G_already"]+c["I_already"]
    return c


def projection(edges,holes,m,n):
    taken=defaultdict(list)
    terminals=[]
    for lo,hi,u,v,_ in holes:
        g,i=edges[0][u],edges[1][v]
        assert max(g.start,i.start)==lo<hi==min(g.end,i.end)
        taken[0,u].append((lo,hi))
        taken[1,v].append((lo,hi))
        # Translate a terminal range directly to a terminal range,
        # in the two retained orders. The original empty word stays.
        terminals.append((i.dest+hi-i.start,g.dest+hi-g.start,hi-lo,b""))
    stops=[h for l,h,*_ in holes]
    amounts=list(accumulate((h-l for l,h,*_ in holes),initial=0))

    def project(x):
        return x-amounts[bisect_right(stops,x)]

    split=Counter()
    for side in (0,1):
        for k,t in enumerate(edges[side]):
            cursor=t.start
            residual=0
            for l,h in taken[side,k]+[(t.end,t.end)]:
                assert cursor<=l<=h<=t.end
                if cursor<l:
                    residual+=1
                    h1,h2=project(l),t.dest+l-t.start
                    assert project(cursor)+l-cursor==h1
                    a,b=(h1,h2) if side==0 else (h2,h1)
                    terminals.append((a,b,l-cursor,b""))
                cursor=h
            name=("G","I")[side]
            split[name+"_residual"]+=residual
            split[name+"_gone"]+=residual==0
            split[name+"_extra"]+=max(0,residual-1)
    return project,project(n),terminals,split


def replay(trace,out):
    out.mkdir(parents=True,exist_ok=False)
    with (HERE/"results/P5/counts.tsv").open() as stream:
        oracle={int(r["block"]):r for r in csv.DictReader(stream,delimiter="\t") if r["rule"]=="stock"}
    runs=Counter()
    facts=[]
    intervals=[]
    for r,thin,thick,rows,strips in blocks(trace,217):
        block,n,m=r["block"],r["n"],r["m"]
        base=oracle[block]
        raw,_=p5.endpoints(r,thin,rows,strips)
        G,I=[gaps(raw,k,n,m) for k in range(2)]
        hits=intersect(G,I)
        exact=[h for h in hits if h[-1]]
        c=addressability(raw,G,I,hits,runs)
        facts.append((block,c))
        for name,holes in (("stock",[]),("whole",exact),("all",hits)):
            project,remaining,edges,splits=projection((G,I),holes,m,n)
            for x,y,w,a in raw:
                assert project(x+w)-project(x)==project(y+w)-project(y)==w
                edges.append((project(x+w),project(y+w),w,bytes([a])))
            sequence,part=[],[]
            result,_=p5.induction(edges,remaining,m,thin,n,part,sequence)
            widest=max(t[2] for t in edges)
            size=256+result["put_bytes"]+result["prefix"]
            assert result["steps"]+len(holes)==r["steps"]
            assert result["put"]==int(base["put"]) and size==int(base["stop"])
            assert result["bands"]==r["bands"] and size<=int(base["limit"])
            if name=="stock":
                assert len(edges)==r["nodes"]
                assert widest==int(base["widest"])
                reference=part
                contacts=sequence
                assert len(contacts)+len(hits)==r["steps"]
            else:
                assert part==reference
                assert sequence==[(project(d),*other) for d,*other in contacts]
            values=Counter(nodes=len(edges),rows_cut=n-remaining,steps_cut=len(holes),
                           widest=widest,widest_changed=widest!=int(base["widest"]),
                           spiral=widest>p5.LIMIT,
                           too_many=len(edges)>3*len(strips)+2,
                           tape_stop=size,**result,**splits)
            digest=hashlib.sha256(repr(part).encode("ascii")).hexdigest()
            intervals.append((block,name,values,digest))
    assert len(facts)==len(oracle)
    all_counts=sum((c for block,c in facts),Counter())
    assert sum(k*v for k,v in runs.items())==all_counts["match"]
    print(dict(sorted(all_counts.items())))
    print("runs>=4",sum(k*v for k,v in runs.items() if k>=4),sorted(runs.items())[:8])
    fields=sorted(all_counts)
    save(out/"positions.tsv",["block",*fields],
         [[i,*[c[k] for k in fields]] for i,c in facts+[("total",all_counts)]])
    save(out/"runs.tsv",["pairs","occurrences"],sorted(runs.items()))
    fields=sorted(set().union(*(set(row[2]) for row in intervals)))
    save(out/"contraction.tsv",["block","rule",*fields,"pieces_sha256"],
         [[i,name,*[c[k] for k in fields],d] for i,name,c,d in intervals])
    totals=[]
    for label in ("stock","whole","all"):
        rows=[c for _,name,c,_ in intervals if name==label]
        combined=sum(rows,Counter())
        combined["widest"]=max(x["widest"] for x in rows)
        print(label,"peak widest",combined["widest"],dict(combined))
        totals.append([label,*[combined[k] for k in fields]])
    save(out/"totals.tsv",["rule",*fields],totals)


if __name__=="__main__":
    replay(*map(Path,sys.argv[1:]))
