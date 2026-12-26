"""P43. Project initially empty sides before the first exchange."""
from bisect import bisect_right
from collections import Counter,defaultdict
from hashlib import sha256
from itertools import accumulate,zip_longest
from pathlib import Path
import sys

import p5,p13,p18
from inventory import blocks
from profile import save


RULES=("gi","exact","contained","disjoint","early","all")


def prepare(raw,n,m):
    gaps=[p18.gaps(raw,t,n,m) for t in range(2)]
    overlaps=p18.intersect(*gaps)
    candidates=[]
    # One whole strip column is a partial bijection. Its lower and
    # higher endpoints have the same relative order at every offset.
    for side,gs in enumerate(gaps):
        q=0
        for j in sorted(range(len(raw)),key=lambda k:raw[k][1-side]):
            record=raw[j]
            s=record[1-side]
            z=record[side]
            w=record[2]
            while q<len(gs) and gs[q].end<=s:
                q+=1
            k=q
            while k<len(gs) and gs[k].start<s+w:
                g=gs[k]
                l,h=max(s,g.start),min(s+w,g.end)
                assert l<h
                full=l==s and h==s+w
                exact=full and g.start==l and g.end==h
                grade=1 if exact else 2 if full else 3 if z+w<=s else 4 if z<s else 5
                candidates.append((grade,l,h,side,k,j))
                k+=1
    return gaps,overlaps,candidates


def project(raw,n,prepared,rule):
    gaps,gi,candidates=prepared
    terminal=defaultdict(list)
    # (offset,replacement position) on each side of the original S
    trim=defaultdict(list)
    ranges=[]
    edges=[]
    c=Counter(gi=len(gi))
    for l,h,u,v,_ in gi:
        g,i=gaps[0][u],gaps[1][v]
        ranges.append((l,h))
        terminal[0,u].append((l,h))
        terminal[1,v].append((l,h))
        edges.append((i.dest+h-i.start,g.dest+h-g.start,h-l,b""))
    use=RULES.index(rule)
    for grade,l,h,side,k,j in candidates:
        if grade>use:
            continue
        start=raw[j][1-side]
        ranges.append((l,h))
        terminal[side,k].append((l,h))
        g=gaps[side][k]
        trim[j,1-side].append((l-start,h-start,g.dest+l-g.start))
        c["GS" if side==0 else "SI"]+=1
        c["grade"+str(grade)]+=1
        c["one_rows"]+=h-l
    ranges.sort()
    assert all(r<=u for (l,r),(u,v) in zip(ranges,ranges[1:]))
    stops=[h for l,h in ranges]
    widths=list(accumulate((h-l for l,h in ranges),initial=0))

    def at(v):
        return v-widths[bisect_right(stops,v)]

    for t,gs in enumerate(gaps):
        for k,g in enumerate(gs):
            prev=g.start
            q=0
            for l,h in sorted(terminal[t,k])+[(g.end,g.end)]:
                assert g.start<=prev<=l<=h<=g.end
                if prev<l:
                    assert at(prev)+l-prev==at(l)
                    a,b=at(l),g.dest+l-g.start
                    edges.append((a,b,l-prev,b"") if t==0 else (b,a,l-prev,b""))
                    q+=1
                prev=h
            c["G" if t==0 else "I"]+=q
            c["gap_gone"]+=q==0
            c["gap_extra"]+=max(q-1,0)
    for j,(x,y,w,a) in enumerate(raw):
        cuts=[sorted(trim[j,t]) for t in range(2)]
        points=sorted({0,w}|{v for z in cuts for l,h,b in z for v in (l,h)})
        indices=[0,0]
        def end(l,h,t,v):
            z=cuts[t]
            while indices[t]<len(z) and z[indices[t]][1]<=l:
                indices[t]+=1
            if indices[t]<len(z):
                left,right,dest=z[indices[t]]
                if left<=l:
                    assert h<=right
                    return dest+h-left
            assert at(v+h)==at(v+l)+h-l
            return at(v+h)
        c["many"]+=len(points)>3
        c["split"]+=len(points)>2
        c["touched"]+=bool(cuts[0] or cuts[1])
        c["both_touched"]+=bool(cuts[0] and cuts[1])
        for l,h in zip(points,points[1:]):
            p,q=end(l,h,0,x),end(l,h,1,y)
            c["fragments"]+=1
            c["settled_fragments"]+=p<=0 and q<=0
            edges.append((p,q,h-l,bytes([a])))
    c["nodes"]=len(edges)
    assert len(edges)==len(gi)+c["G"]+c["I"]+c["fragments"]
    c["above_guard"]=len(edges)>3*len(raw)+2
    c["rows_cut"]=n-at(n)
    c["live_rows"]=at(n)
    return at,edges,c


def analyse(r,raw,thin,ref):
    n,m=r["n"],r["m"]
    prepared=prepare(raw,n,m)
    stock=[(x+w,y+w,w,bytes([a])) for x,y,w,a in raw]
    for side,gs in enumerate(prepared[0]):
        for g in gs:
            w=g.end-g.start
            p,q=g.end,g.dest+w
            stock.append((p,q,w,b"") if side==0 else (q,p,w,b""))
    pieces,tape=[],[]
    initial,merged=p5.induction(stock,n,m,thin,n,pieces,tape)
    tape=[v[:4] for v in tape if v[2] and v[3]]
    old_digest=sha256(repr(pieces).encode()).hexdigest()
    assert old_digest==ref["pieces_sha256"] and initial["steps"]==r["steps"]
    assert initial["put"]==len(tape) and len(stock)==r["nodes"]
    for rule in RULES:
        at,edges,c=project(raw,n,prepared,rule)
        now,calls=[],[]
        result,merged_now=p5.induction(edges,at(n),m,thin,n,now,calls)
        calls=[v[:4] for v in calls if v[2] and v[3]]
        before=[(at(d),w,a,b) for d,w,a,b in tape]
        c.update(result)
        c["blocks"]=1
        c["strips"]=len(raw)
        c["previous_nodes"]=len(stock)
        c["original_steps"]=r["steps"]
        c["saved_steps"]=r["steps"]-result["steps"]
        c["extra_vs_GI"]=c["saved_steps"]-c["gi"]
        c["tape_delta"]=result["put_bytes"]+result["prefix"]-initial["put_bytes"]-initial["prefix"]
        c["stop"]=256+result["put_bytes"]+result["prefix"]
        c["stop_changed"]=c["tape_delta"]!=0
        c["guard_changed"]=max(e[2] for e in edges)!=max(e[2] for e in stock)
        c["order_change"]=before!=calls
        c["operands_changed"]=[v[2:] for v in calls]!=[v[2:] for v in before]
        c["pieces_change"]=pieces!=now
        c["refined_change"]=merged!=merged_now
        c["extra_bands"]=result["bands"]-initial["bands"]
        c["extra_puts"]=result["put"]-initial["put"]
        c["extra_pieces"]=len(now)-len(pieces)
        assert not c["refined_change"]
        w=[]
        for label,a,b in (("tape",before,calls),("pieces",pieces,now)):
            if a!=b:
                i,x,y=next((k,x,y) for k,(x,y) in enumerate(zip_longest(a,b)) if x!=y)
                w.append([rule,r["block"],label,i,repr(x),repr(y)])
        assert c["saved_steps"]>=0 and c["stop"]==256+c["put_bytes"]+c["prefix"]
        yield rule,c,sha256(repr(now).encode()).hexdigest(),sha256(repr(calls).encode()).hexdigest(),w


def main(path,out):
    ref={int(r["block"]):r for r in p13.table("P18/contraction") if r["rule"]=="stock"}
    observations=[]
    examples={}
    sums=defaultdict(Counter)
    for r,thin,thick,rows,strips in blocks(path,217):
        raw,_=p5.endpoints(r,thin,rows,strips)
        for rule,c,d1,d2,fail in analyse(r,raw,thin,ref[r["block"]]):
            observations.append((r["block"],rule,c,d1,d2))
            sums[rule].update(c)
            for example in fail:
                examples.setdefault((rule,example[2]),example)
    fields=sorted(set().union(*(set(c) for c in sums.values())))
    for rule,c in sums.items():
        assert c["blocks"]==117 and c["strips"]==375526 and c["gi"]==217763
        print(rule,*(c[k] for k in "GS SI saved_steps extra_vs_GI nodes above_guard many order_change pieces_change tape_delta".split()))
    out.mkdir(parents=True)
    save(out/"blocks.tsv",["block","rule",*fields,"pieces_sha256","tape_sha256"],
         [[b,k,*[c[x] for x in fields],d1,d2] for b,k,c,d1,d2 in observations])
    save(out/"summary.tsv",["rule",*fields],[[k,*[c[x] for x in fields]] for k,c in sums.items()])
    save(out/"witnesses.tsv",["rule","block","kind","ordinal","expected","actual"],examples.values())


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
