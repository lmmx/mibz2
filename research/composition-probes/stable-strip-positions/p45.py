"""P45. Join common terminal extents in input order, before elimination."""
from collections import Counter,defaultdict
from hashlib import sha256
from pathlib import Path
import sys

import p5,p8,p13,p43
from inventory import blocks
from profile import save

NAMES=("gi","disjoint","aligned","exact")


def choose(prep,name):
    gaps,hits,claims=prep
    if name=="aligned":
        hits=[v for v in hits if gaps[0][v[2]].start==gaps[1][v[3]].start or
                                gaps[0][v[2]].end==gaps[1][v[3]].end]
    if name=="exact":
        hits=[v for v in hits if v[4]]
    return gaps,hits,claims


def groups(prep,limit):
    # Two independent cursors. Update the names of the two tails
    # abstractly, before the next append and before knowing any S path.
    (gs,is_),hits,_=prep
    nodes=[]
    c=Counter()
    count=0
    spans=[]
    ta,tb=1,2
    end_a=end_b=None
    last_raw=None
    aoff=boff=0
    for l,h,u,v,exact in hits:
        g,i=gs[u],is_[v]
        a,b=i.dest+l-i.start,g.dest+l-g.start
        if end_a is not None:
            assert end_a<=a and end_b<=b
            if end_a!=a:
                ta=1
            if end_b!=b:
                tb=2
            c["skip_a"]+=end_a<a
            c["skip_b"]+=end_b<b
            c["skip_both"]+=end_a<a and end_b<b
        length=h-l
        live=ta==tb
        assert live==(end_a==a and end_b==b)
        if live:
            assert aoff==boff
            c["extend"]+=1
            c["cross_raw"]+=last_raw!=l
            c["new_g"]+=w!=u
            c["new_i"]+=z!=v
        else:
            c["open"]+=1
        if live and nodes[-1][2]+length<=limit:
            x,y,prev,t=nodes.pop()
            assert (x,y,t)==(a,b,b"")
            length+=prev
            count+=1
        else:
            if count:
                spans.append(count)
            count=1
            ta=tb=len(nodes)+3
            c["width_blocked"]+=live
        w,z=u,v
        end_a,end_b=a+h-l,b+h-l
        aoff,boff=end_a-a,end_b-b
        last_raw=h
        nodes.append((end_a,end_b,length,b""))
        c["start_both"]+=g.start==i.start
        c["end_both"]+=g.end==i.end
        c["exact"]+=exact
    if count:
        spans.append(count)
    assert sum(spans)==len(hits)==c["open"]+c["extend"]
    assert len(spans)==len(nodes)==c["open"]+c["width_blocked"]
    c.update(common=len(hits),common_nodes=len(nodes),runs_gt1=sum(k>1 for k in spans),
             runs_ge4=sum(k>=4 for k in spans),max_run=max(spans,default=0),
             max_width=max((e[2] for e in nodes),default=0),
             retained_rows=sum(h-l for l,h,*_ in hits))
    return nodes,c,spans


def both_orders(old,new):
    for axis in (0,1):
        before=sorted(old,key=lambda v:v[axis])
        after=sorted(new,key=lambda v:v[axis])
        i=0
        for row in after:
            l=row[axis]
            stop=l+row[2]
            while l<stop:
                prior=before[i]
                assert prior[axis]==l and prior[1-axis]-l==row[1-axis]-row[axis]
                assert prior[3]==row[3]
                l+=prior[2]
                i+=1
            assert l==stop
        assert i==len(before)


def analyse(r,raw,thin,ref):
    n,m=r["n"],r["m"]
    data=p43.prepare(raw,n,m)
    for name in NAMES:
        selected=choose(data,name)
        at,edges,meta=p43.project(raw,n,selected,"disjoint" if name=="disjoint" else "gi")
        merged,c,runs=groups(selected,32768)
        count=len(selected[1])
        original=edges[:count]
        assert all(x<=0 and y<=0 and not t for x,y,w,t in original)
        order=[(x-w,y-w,w,t) for x,y,w,t in original]
        actual=[(x-w,y-w,w,t) for x,y,w,t in merged]
        both_orders(order,actual)
        curr=merged+edges[count:]
        result=[]
        witness=[]
        counts,_=p5.induction(curr,at(n),m,thin,n,result,witness)
        tape=[v[:4] for v in witness if v[2] and v[3]]
        if name=="gi":
            pieces,seen=[],[]
            old,_=p5.induction(edges,at(n),m,thin,n,pieces,seen)
            assert sha256(repr(pieces).encode()).hexdigest()==ref["pieces_sha256"]
            ranks=p8.seal(pieces,thin)
            literals,cuts,starts=p8.cuts(ranks)
            reference=[v[2:4] for v in seen if v[2] and v[3]]
            starts_bytes=sum(t[2] for t in ranks)
            assert starts_bytes==m and old["bands"]==r["bands"]
        assert [v[2:4] for v in tape]==reference
        assert 256+counts["put_bytes"]+counts["prefix"]==int(ref["stop"])
        both_orders(pieces,result)
        test=p8.seal(result,thin)
        p8.check(ranks,test)
        long,seams,now=p8.cuts(test)
        assert long==literals and now<=starts
        assert set(seams)==set(cuts)&now
        assert len(result)+count-len(merged)==len(pieces)
        assert len(test)==counts["bands"]
        lost=starts-now
        assert lost<=set(cuts)
        c.update(blocks=1,strips=len(raw),m=m,old_nodes=len(edges),nodes=len(curr),
                 too_many=len(curr)>3*len(raw)+2,old_pieces=len(pieces),pieces=len(result),
                 old_bands=len(ranks),bands=len(test),removed=len(lost),
                 returned_seams=count-len(merged)-len(lost),ceiling=len(cuts),remaining=len(seams),
                 nonliteral=len(long),steps=counts["steps"],max_input=max(t[2] for t in curr),
                 puts=len(tape),smaller4_before=sum(t[2]<4 for t in ranks),
                 smaller4_after=sum(t[2]<4 for t in test))
        assert c["returned_seams"]>=0
        yield name,c,runs,sha256(repr(result).encode()).hexdigest()


def main(trace,out):
    ref={int(r["block"]):r for r in p13.table("P43/blocks") if r["rule"]=="gi"}
    rows=[]
    hist=defaultdict(Counter)
    for r,thin,_,volume,sw in blocks(trace,217):
        raw,_=p5.endpoints(r,thin,volume,sw)
        for name,c,runs,digest in analyse(r,raw,thin,ref[r["block"]]):
            rows.append((r["block"],name,c,digest))
            hist[name].update(runs)
    cols=sorted(set().union(*(set(c) for _,_,c,_ in rows)))
    roll=[]
    for name in NAMES:
        items=[c for _,n,c,d in rows if n==name]
        t=sum(items,Counter())
        assert t["blocks"]==117 and t["ceiling"]==107375
        for k in [k for k in cols if k.startswith("max_")]:
            t[k]=max(c[k] for c in items)
        print(name,*(t[k] for k in "common common_nodes max_width width_blocked removed returned_seams nodes".split()))
        roll.append([name,*[t[k] for k in cols]])
    out.mkdir(parents=True)
    save(out/"blocks.tsv",["block","rule",*cols,"pieces_sha256"],
         [[b,n,*[c[k] for k in cols],d] for b,n,c,d in rows])
    save(out/"summary.tsv",["rule",*cols],roll)
    save(out/"runs.tsv",["rule","length","count"],
         [[n,x,k] for n,h in hist.items() for x,k in sorted(h.items())])


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
