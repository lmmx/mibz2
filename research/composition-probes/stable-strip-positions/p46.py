"""P46. A certified raw occupied stretch joins two common terminal ranges."""
from collections import Counter,defaultdict
from itertools import accumulate
from pathlib import Path
import sys

import p5,p8,p13,p18,p27,p43,p45
from inventory import blocks
from profile import save,sha

KINDS=("catch","unit","scaled","fold1024","fold2048","fold4096","tile16","tile256","tile512","proportional")
MODES=("single","prefer","retry")


def spans(parts):
    return [(g.end,h.start) for g,h in zip(parts,parts[1:])]


def find(left,right,expected,n,site,kind,mode):
    # Advance refers to occupied range number, independently on
    # the two sides. A hit is a full start and end comparison.
    ordered=kind in ("unit","scaled","catch")
    if not ordered:
        if kind.startswith("tile"):
            width=int(kind[4:])
            key=lambda x:x[site]//width
        elif kind.startswith("fold"):
            mask=int(kind[4:])-1
            key=lambda x:(x[site]>>4)&mask
        else:
            key=lambda x:x[site]*len(left)//(n+1)
        table={key(e):i for i,e in enumerate(left)}
    decisions=p27.Branch()
    advance=p27.Branch()
    extra=p27.Branch()
    probes=empty=follow=good=again=0
    j=0
    last=-1
    hits=[]
    for i,pair in enumerate(right):
        trial=-1
        if mode!="single" and last>=0:
            trial=last+1
            probes+=1
            follow+=1
            ok=trial<len(left) and left[trial]==pair
            good+=ok
            if mode=="retry":
                extra(ok)
                if not ok:
                    again+=1
                    trial=-1
        if trial<0:
            if ordered:
                if kind=="catch":
                    while j+1<len(left) and left[j][site]<pair[site]:
                        advance(True)
                        j+=1
                        probes+=1
                    advance(False)
                trial=j
            else:
                trial=table.get(key(pair),-1)
                empty+=trial<0
            probes+=1
        if ordered and kind!="catch":
            d=pair[site]-left[min(trial,len(left)-1)][site]
            step=0 if d<0 else 1 if d==0 else 2 if kind=="unit" else min(8,2+(d>>8))
            j=min(len(left)-1,trial+step)
        ok=0<=trial<len(left) and left[trial]==pair
        decisions(ok)
        if ok:
            assert expected[i]==trial
            hits.append((trial,i))
            last=trial
        else:
            last=-1
    if kind=="catch" and mode=="single":
        assert len(hits)==len(expected)
    return hits,Counter(asks=len(right),probes=probes,miss=decisions.scalar,hist=decisions.gshare,
                        catch_tests=advance.n,catch_miss=advance.scalar,follow=follow,follow_hit=good,
                        retries=again,extra_miss=extra.scalar,blank=empty,
                        table_placed=0 if ordered else len(table),
                        collisions=0 if ordered else len(left)-len(table))


def potential(g,i,ends,u,v):
    # Two certified common pieces. Their joining boundary is an
    # original I boundary in retained order, possibly a byte seam.
    a,b,c,d=g[u],g[u+1],i[v],i[v+1]
    assert a.end==c.end<b.start==d.start
    j=min(a.end-a.start,c.end-c.start)
    k=min(b.end-b.start,d.end-d.start)
    x=a.start==c.start
    y=b.end==d.end
    assert j>0 and k>0
    return (j,k,x,y,c.dest+c.end-c.start not in ends)


def claims(hits,terms):
    count=equal=used=gonly=ionly=both=0
    rows=0
    pr=ps=-2
    for u,v in hits:
        j,k,x,y,band=terms[u,v]
        left=u==pr+1
        right=v==ps+1
        repeat=left and right
        if repeat:
            assert x
        both+=repeat
        gonly+=left and not right
        ionly+=right and not left
        used+=band
        equal+=x+y-repeat
        count+=2-repeat
        rows+=k+(0 if repeat else j)
        pr,ps=u,v
    return Counter(found=len(hits),shared=both,claimed=count,equal=equal,g_only=gonly,i_only=ionly,
                   common_nodes=len(hits)-both,removed=used,node_save=equal+len(hits),literal_volume=rows)


def full(raw,n,m,thin,prepared,hits,terms,ref):
    (g,i),overlaps,_=prepared
    selected=set()
    c=claims(hits,terms)
    l_starts=sorted(x for x,y,w,a in raw)
    r_starts=sorted(y for x,y,w,a in raw)
    ends=set(x-m for x in accumulate(thin))
    for u,v in hits:
        selected.update(((u,v),(u+1,v+1)))
        a,b=g[u].seq,g[u+1].seq
        e,f=i[v].seq,i[v+1].seq
        assert b>a and f>e
        c["single_both"]+=b-a==f-e==1
        c["unequal_counts"]+=b-a!=f-e
        c["different_partition"]+=l_starts[a:b]!=r_starts[e:f]
        c["L_mass"]+=b-a
        c["F_mass"]+=f-e
        c["occupied"]+=g[u+1].start-g[u].end
        assert (i[v].dest+i[v].end-i[v].start not in ends)==terms[u,v][4]
    chosen=[x for x in overlaps if (x[2],x[3]) in selected]
    assert len(chosen)==len(selected)==c["claimed"]
    assert sum(x[4] for x in chosen)==c["equal"]
    p=((g,i),chosen,[])
    at,edges,em=p43.project(raw,n,p,"gi")
    assert em["gap_extra"]==0
    pre,counts,_=p45.groups(p,1<<30)
    assert counts["extend"]==len(hits)
    assert len(pre)==c["common_nodes"]
    now=pre+edges[len(chosen):]
    pieces,log=[],[]
    initial,original,_=p43.project(raw,n,((g,i),[],[]),"gi")
    before,_=p5.induction(original,initial(n),m,thin,n,pieces,log)
    new,witness=[],[]
    after,_=p5.induction(now,at(n),m,thin,n,new,witness)
    assert [(at(d),s,a,b) for d,s,a,b,*_ in log if a and b]==[v[:4] for v in witness if v[2] and v[3]]
    assert before["steps"]-after["steps"]==len(chosen)
    assert sha(repr(new).encode())==ref["pieces_sha256"]
    p45.both_orders(pieces,new)
    r,s=p8.seal(pieces,thin),p8.seal(new,thin)
    p8.check(r,s)
    assert p8.cuts(r)[0]==p8.cuts(s)[0] and len(r)-len(s)==c["removed"]
    assert len(original)-len(now)==c["node_save"]
    c.update(steps=after["steps"],nodes=len(now),bands=len(s),old_nodes=len(original),
             max_join=counts["max_width"],old_widest=max(a[2] for a in original),
             new_widest=max(a[2] for a in now),large_join=counts["max_width"]>32768,
             puts=after["put"],tape_stop=after["put_bytes"]+after["prefix"]+256)
    return c


def main(trace,out):
    totals=defaultdict(Counter)
    checks=[]
    by_block=[]
    ref={int(r["block"]):r for r in p13.table("P45/blocks") if r["rule"]=="gi"}
    for r,thin,_,volume,sw in blocks(trace,217):
        n,m=r["n"],r["m"]
        raw,_=p5.endpoints(r,thin,volume,sw)
        data=p43.prepare(raw,n,m)
        g,i=data[0]
        a,b=spans(g),spans(i)
        assert a and b
        index={v:u for u,v in enumerate(a)}
        targets={j:index[q] for j,q in enumerate(b) if q in index}
        hits=[(u,v) for v,u in targets.items()]
        ends=set(x-m for x in accumulate(thin))
        terms={(u,v):potential(g,i,ends,u,v) for u,v in hits}
        c=full(raw,n,m,thin,data,hits,terms,ref[r["block"]])
        c.update(blocks=1,G=len(g),I=len(i),L_stretches=len(a),F_stretches=len(b))
        checks.append((r["block"],c))
        for site,lab in enumerate(("start","end")):
            for kind in KINDS:
                for mode in (("single",) if kind in ("catch","tile16") else MODES):
                    h,cost=find(a,b,targets,n,site,kind,mode)
                    cost.update(claims(h,terms))
                    totals[lab,kind,mode].update(cost)
                    by_block.append((r["block"],lab,kind,mode,cost))
    total=sum((c for b,c in checks),Counter())
    for k in ("max_join","old_widest","new_widest"):
        total[k]=max(c[k] for b,c in checks)
    print(dict(total))
    fields=sorted(total)
    cols=sorted(set().union(*(set(v) for v in totals.values())))
    out.mkdir(parents=True)
    save(out/"geometry.tsv",["block",*fields],[[b,*[v[k] for k in fields]] for b,v in checks+[("total",total)]])
    save(out/"visibility.tsv",["site","kind","mode",*cols],
         [[*key,*[v[k] for k in cols]] for key,v in totals.items()])
    save(out/"blocks.tsv",["block","site","kind","mode",*cols],
         [[b,s,k,m,*[v[x] for x in cols]] for b,s,k,m,v in by_block])


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
