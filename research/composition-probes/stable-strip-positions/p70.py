"""P70. Move a prelinked S stretch only at a known common start or end."""
from collections import Counter,defaultdict
from pathlib import Path
import sys

import p5,p8,p43,p45,p53
from inventory import blocks
from profile import save,sha

MODES={"control":(), "A":(0,), "B":(1,), "both":(0,1), "lead":(0,1)}


def events(gs,n,mode,c):
    # Never recompute a carried cursor from its original left edge.
    p=[0,0]
    end=[len(g) for g in gs]
    a=[g[0].start if g else n for g in gs]
    def consume(t):
        p[t]+=1
        a[t]=n if p[t]==end[t] else gs[t][p[t]].start
    def transfer(t,l):
        if t in MODES[mode]:
            c["probes"]+=1
            h=a[t]
            stop=gs[1-t][p[1-t]].end
            assert a[1-t]==l<h and l<stop
            if h<=stop:
                c["drain"]+=int(h==stop)
                c["end_move"]+=int(h==n)
                yield "AB"[t],l,h,*p
                if h==stop:
                    consume(1-t)
                else:
                    a[1-t]=h
    if mode=="lead" and min(a)==0<max(a):
        yield from transfer(int(a[1]>0),0)
    while p!=end:
        if n in a:
            t=int(a[0]==n)
            yield "GI"[t],a[t],gs[t][p[t]].end,*p
            consume(t)
            continue
        r=[gs[t][p[t]].end for t in (0,1)]
        t=int(r[1]<r[0])
        if a[0]!=a[1] and r[0]!=r[1]:
            yield "GI"[t],a[t],r[t],*p
            consume(t)
            continue
        if a[0]!=a[1]:
            yield "GI"[int(a[1]<a[0])],min(a),max(a),*p
        h=r[t]
        yield "C",max(a),h,*p
        consume(t)
        if r[0]==r[1]:
            consume(1-t)
        else:
            a[1-t]=h
            yield from transfer(t,h)


def assemble(raw,n,m,pre,mode):
    gs,_,claims=pre
    ns=len(raw)
    arr=[sorted(range(ns),key=lambda j:raw[j][t]) for t in (0,1)]
    empty_ord={(1-side,j):(q,l,h,side,u,j) for q,l,h,side,u,j in claims if q<=2}
    slots=[defaultdict(list),defaultdict(list)]
    neg=[[],[]]
    moved=[set(),set()]
    widths=[s[2] for s in raw]
    words=[bytes([s[3]]) for s in raw]
    hits=[]
    takes=[]
    c=Counter(blocks=1,strips=ns)
    stream=list(events(gs,n,mode,c))
    if mode=="control":
        assert stream==list(p53.events(*gs,ns,"aligned"))
    for name,l,h,u,v in stream:
        p=(u,v)
        assert l<h<=n
        if name in "AB":
            t="AB".index(name)
            lo=gs[t][p[t]-1].seq if p[t] else 0
            hi=gs[t][p[t]].seq if p[t]!=len(gs[t]) else ns
            assert lo<hi
            k=l
            for j in arr[t][lo:hi]:  # audit links in their original order
                assert j not in moved[t] and raw[j][t]==k
                q,x,y,side,owner,j0=claim=empty_ord[t,j]
                k+=raw[j][2]
                assert (x,y,side,owner,j0)==(raw[j][t],k,1-t,p[1-t],j)
                neg[t].append(j)
                moved[t].add(j)
                takes.append(claim)
            assert k==h
            c["moves"]+=1
            c["runs_"+name]+=1
            c["single"]+=int(hi-lo==1)
            c["strips_"+name]+=hi-lo
            c["taken"]+=hi-lo
            c["moved_mass"]+=h-l
            continue
        if name=="C":
            g,i=gs[0][u],gs[1][v]
            assert l==max(g.start,i.start) and h==min(g.end,i.end)
            hits.append((l,h,u,v,g.start==i.start and g.end==i.end))
            if neg[0] and neg[1] and neg[0][-1]==neg[1][-1]:
                j=neg[0][-1]
                if j<ns:
                    c["false_extension"]+=1
                elif widths[j]+h-l<=32768:
                    widths[j]+=h-l
                    c["joined"]+=1
                    continue
                else:
                    c["wide"]+=1
        j=len(widths)
        widths.append(h-l)
        words.append(b"")
        c[name]+=1
        for t in (0,1):
            if name=="GI"[t]:
                slots[t][gs[t][p[t]].seq].append(j)
            else:
                neg[t].append(j)
    c["both_s"]=len(moved[0]&moved[1])
    c["common"]=len(hits)
    c["nodes"]=len(widths)
    c["too_many"]=int(len(widths)>=65535)
    c["wide_initial"]=int(max(widths)>32768)
    proj=gs,hits,takes
    at,reference,meta=p43.project(raw,n,proj,"contained")
    joint,proof,_=p45.groups(proj,32768)
    assert proof["extend"]==c["joined"]+c["wide"]
    assert not meta["split"] and meta["settled_fragments"]==c["both_s"]
    reference=joint+reference[len(hits):]
    axes=[]
    for t in (0,1):
        pos=[]
        for k in range(ns+1):
            if k and arr[t][k-1] not in moved[t]:
                pos.append(arr[t][k-1])
            pos.extend(slots[t][k])
        ends=[None]*len(widths)
        d=-m
        for items,stop in [(neg[t],0),(pos,at(n))]:
            for j in items:
                assert ends[j] is None
                d+=widths[j]
                ends[j]=d
            assert d==stop
        assert None not in ends
        axes.append(ends)
    actual=list(zip(*axes,widths,words))
    assert sorted(reference)==sorted(actual)
    return c,at,actual,set(hits)


def analyse(r,raw,thin):
    n,m=r["n"],r["m"]
    pre=p43.prepare(raw,n,m)
    _,initial,_=p43.project(raw,n,(pre[0],[],[]),"gi")
    pieces,tape=[],[]
    original,_=p5.induction(initial,n,m,thin,n,pieces,tape)
    assert original["steps"]==r["steps"]
    operands=[x[:4] for x in tape if x[2] and x[3]]
    bands=p8.seal(pieces,thin)
    for mode in MODES:
        c,at,actual,hits=assemble(raw,n,m,pre,mode)
        now,log=[],[]
        finish,_=p5.induction(actual,at(n),m,thin,n,now,log)
        calls=[x[:4] for x in log if x[2] and x[3]]
        assert calls==[(at(k),w,x,y) for k,w,x,y in operands], (r["block"],mode,"tape")
        assert all(original[k]==finish[k] for k in ("put","put_bytes","prefix"))
        p45.both_orders(pieces,now)
        wired=p8.seal(now,thin)
        p8.check(bands,wired)
        assert p8.cuts(bands)[0]==p8.cuts(wired)[0]
        if mode=="control":
            prior=hits
            before=finish
            old_cuts=p8.cuts(wired)[2]
            old_nodes=c["nodes"]
            assert finish["steps"]+len(hits)==original["steps"]
        c.update(steps=finish["steps"],extra_steps=before["steps"]-finish["steps"],
                 lost_c=len(prior-hits),added_c=len(hits-prior),node_save=old_nodes-c["nodes"],
                 puts=finish["put"],stop=256+finish["put_bytes"]+finish["prefix"],
                 bands=len(wired),cuts_added=len(p8.cuts(wired)[2]-old_cuts),
                 cuts_lost=len(old_cuts-p8.cuts(wired)[2]),rows=n-at(n))
        yield mode,c,sha(repr(calls).encode()),sha(repr(now).encode())


def main(path,out):
    data=[]
    totals=defaultdict(Counter)
    for r,thin,_,rows,strips in blocks(path,217):
        raw,_=p5.endpoints(r,thin,rows,strips)
        for key,c,t,b in analyse(r,raw,thin):
            data.append((r["block"],key,c,t,b))
            totals[key].update(c)
    ctl=totals["control"]
    assert (ctl["blocks"],ctl["strips"],ctl["common"],ctl["nodes"])==(117,375526,187809,672328)
    fields=sorted(set().union(*(set(c) for c in totals.values()))|
                  {"false_extension","wide","too_many","wide_initial"})
    out.mkdir(parents=True)
    save(out/"blocks.tsv",["block","mode",*fields,"tape_sha256","pieces_sha256"],
         [[b,k,*[c[f] for f in fields],t,w] for b,k,c,t,w in data])
    save(out/"summary.tsv",["mode",*fields],[[k,*[c[f] for f in fields]] for k,c in totals.items()])
    keys="probes moves single strips_A strips_B both_s added_c lost_c extra_steps node_save false_extension wide".split()
    print("mode",*keys)
    for k,c in totals.items():
        print(k,*[c[f] for f in keys])


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
