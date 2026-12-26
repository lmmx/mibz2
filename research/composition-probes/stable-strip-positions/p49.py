"""P49. Combine ordinal success with exact terminal continuity at emission."""
from collections import Counter,defaultdict
from pathlib import Path
import sys

import p5,p8,p13,p14,p18,p19,p27,p43,p44,p45,p48
from inventory import blocks
from profile import save,sha

MODES=("unit","scaled","tile16","fold2048","fold4096","next2048","next4096")


def find(g,i,mode,inner):
    # For all policies a hit is a checked original positive gap.
    # Compare both endpoints. No stored membership across blocks.
    direct=mode not in ("unit","scaled")
    prefer=mode.startswith("next")
    if direct:
        mask=65535 if mode=="tile16" else int(mode[-4:])-1
        lut={(a.end>>4)&mask:q for q,a in enumerate(g)}
    c=Counter(asks=len(i),source=len(g),blocks=1)
    bm=p27.Branch()
    close=p27.Branch()
    old=p27.Branch()
    ordinal=p27.Branch()
    opencase=p27.Branch()
    cur=0
    prior=-1
    hits=[]
    groups=[]
    chain=0
    for j,b in enumerate(i):
        if direct:
            use=prefer and prior>=0
            cur=prior+1 if use else lut.get((b.end>>4)&mask,-1)
            c["hint_next"]+=use
            c["blank"]+=cur<0
        a=g[cur] if 0<=cur<len(g) else None
        found=a is not None and a.start==b.start and a.end==b.end
        if a is not None:
            c["same_end"]+=a.end==b.end
            c["width_failure"]+=a.end==b.end and not found
        if inner and (cur==0 or cur+1==len(g) or j+1==len(i)):
            c["excluded"]+=found
            found=False
        width=b.end-b.start
        keep=found and prior>=0 and cur==prior+1
        bm(found)
        old(prior>=0)
        if found:
            hits.append((cur,j))
            c["raw_rows"]+=width
            c["prior"]+=prior>=0
            opencase(prior>=0)
            if prior>=0:
                ordinal(keep)
            if not direct or prefer:
                assert prior<0 or keep
            if keep and chain+width>32768:
                c["limit"]+=1
                keep=False
            if keep:
                groups[-1].append((cur,j))
                chain+=width
            else:
                groups.append([(cur,j)])
                chain=width
            c["max_width"]=max(chain,c["max_width"])
            c["max_run"]=max(len(groups[-1]),c["max_run"])
        else:
            close(prior>=0)
            chain=0
        prior=cur if found else -1
        if not direct:
            # Clamp as in P20. The last alternative is charged even
            # when the last L end precedes more than one F end.
            d=b.end-a.end
            step=0 if d<0 else 1 if not d else (2 if mode=="unit" else min(8,2+(d>>8)))
            cur=min(len(g)-1,cur+step)
            c["advance"+str(min(step,3))]+=1
    c.update(hits=len(hits),groups=len(groups),joins=len(hits)-len(groups),
             consecutive=c["prior"],touch_end=prior>=0,
             miss=bm.scalar,hist=bm.gshare,flush=close.scalar,flush_hist=close.gshare,
             prior_test=old.scalar,ordinal=ordinal.scalar,ordinal_calls=ordinal.n,
             opening_test=opencase.scalar,table_filled=len(lut) if direct else 0)
    return hits,groups,c


def ordered(g,i,groups,ns,stats,m):
    # The positive top neighbours of any internal G are the preceding
    # and following S. All S are present. A run removed from negative
    # B representation has one predecessor and one successor there.
    ids=[a.seq+q+1 for q,a in enumerate(g)]
    out=[]
    u=v=0
    end=ns+len(g)
    last=0
    top_ids=[]
    bottom_ids=[]
    live=Counter()
    for k,run in enumerate(groups):
        first,j=run[0]
        final,h=run[-1]
        assert first>=u and j>=v
        assert final-first==h-j==len(run)-1
        for ix in range(v,j):
            last+=1
            top_ids.append((end+last,i[ix].end-i[ix].start))
        for ix in range(u,first):
            bottom_ids.append((ids[ix],g[ix].end-g[ix].start))
        width=0
        for a,b in run:
            loc=ids[a]
            assert loc==g[a].seq+1+a
            assert 1<=loc<=end
            width+=g[a].end-g[a].start
            if loc==1 or loc==end:
                live["outer_positive"]+=1
            else:
                assert a==0 or ids[a-1]<loc-1
                assert a+1==len(g) or ids[a+1]>loc+1
        assert width==sum(i[b].end-i[b].start for a,b in run)
        assert 0<width<=32768
        live["first_B_head"]+=first==0
        live["last_B_tail"]+=final==len(g)-1
        live["adjacent_B_runs"]+=bool(k) and first==u
        live["adjacent_A_runs"]+=bool(k) and j==v
        live["B_ahead_distance"]+=ids[final]-ids[first]
        live["singleton"]+=len(run)==1
        # B predecessor may be the preceding new terminal, never a
        # detached address. Install its forward link at the splice.
        if bottom_ids:
            assert bottom_ids[-1][0]==(end+last-(j-v) if k and first==u else ids[first-1])
        last+=1
        top_ids.append((end+last,width))
        bottom_ids.append((end+last,width))
        b0,a0=g[first].dest,i[j].dest
        out.append((a0+width,b0+width,width,b""))
        u,v=final+1,h+1
    for ix in range(v,len(i)):
        last+=1
        top_ids.append((end+last,i[ix].end-i[ix].start))
    for ix in range(u,len(g)):
        bottom_ids.append((ids[ix],g[ix].end-g[ix].start))
    assert sum(w for t,w in top_ids)==sum(w for t,w in bottom_ids)==m
    assert len(top_ids)==len(i)-stats["joins"] and end+last<=3*ns+2
    assert len(bottom_ids)==len(g)-stats["joins"]
    assert len(set(t for t,w in top_ids)&set(t for t,w in bottom_ids))==len(groups)
    live.update(slots=end+last,abandoned=stats["hits"],slots_reused=end+last-len(groups),
                abandoned_reuse=stats["joins"],A_patch_new=2*len(top_ids),B_patch_new=2*len(groups),
                B_patch_reuse=2*(len(groups)-live["singleton"]),A_patch_reuse=2*len(top_ids))
    stats.update(live)
    return out


def example(r,raw,thin,ref):
    n,m=r["n"],r["m"]
    prep=p43.prepare(raw,n,m)
    g,i=prep[0]
    _,initial,_=p43.project(raw,n,(prep[0],[],[]),"gi")
    pieces,log=[],[]
    old,_=p5.induction(initial,n,m,thin,n,pieces,log)
    assert sha(repr(pieces).encode())==ref["pieces_sha256"]
    order=[v[:4] for v in log if v[2] and v[3]]
    sealed=p8.seal(pieces,thin)
    for mode in MODES:
        for inner in (False,True):
            hits,groups,c=find(g,i,mode,inner)
            if inner:
                assert not any(x==0 or x+1==len(g) or y+1==len(i) for x,y in hits)
            joint=ordered(g,i,groups,len(raw),c,m)
            actual=[(g[u].start,g[u].end,u,v,True) for u,v in hits]
            at,edges,stats=p43.project(raw,n,(prep[0],actual,[]),"gi")
            active=joint+edges[len(hits):]
            assert len(active)==r["nodes"]-len(hits)-c["joins"]
            assert len(active)==c["slots"]-c["abandoned"]==c["slots_reused"]-c["abandoned_reuse"]
            now,writes=[],[]
            after,_=p5.induction(active,at(n),m,thin,n,now,writes)
            assert after["steps"]+len(hits)==r["steps"] and after["put"]==old["put"]
            assert [(at(d),w,x,y) for d,w,x,y in order]==[v[:4] for v in writes if v[2] and v[3]]
            assert max(e[2] for e in active)<=32768 and max(e[2] for e in initial)<=32768
            p45.both_orders(pieces,now)
            result=p8.seal(now,thin)
            p8.check(sealed,result)
            assert p8.cuts(sealed)[0]==p8.cuts(result)[0]
            assert len(pieces)-len(now)==c["joins"] and len(result)==after["bands"]
            c.update(nodes=len(active),saved_bands=len(sealed)-len(result),
                     steps=after["steps"],puts=after["put"],bytes=after["put_bytes"]+after["prefix"])
            weighted=[(x,y,w,len(t)) for x,y,w,t in active]
            freq=p19.classes(weighted,at(n),set())
            yield mode,int(inner),c,freq


def main(w,out):
    ref={int(r["block"]):r for r in p13.table("P43/blocks") if r["rule"]=="gi"}
    details=[]
    shapes=defaultdict(Counter)
    for r,thin,_,volume,sw in blocks(w/"stock.trace",217):
        raw,_=p5.endpoints(r,thin,volume,sw)
        for mode,inner,c,freq in example(r,raw,thin,ref[r["block"]]):
            details.append((r["block"],mode,inner,c))
            shapes[mode,inner].update(freq)
    totals={}
    for arm in shapes:
        some=[v for b,k,j,v in details if (k,j)==arm]
        c=sum(some,Counter())
        for field in ("max_width","max_run"):
            c[field]=max(v[field] for v in some)
        assert c["blocks"]==117 and c["puts"]==809619 and c["bytes"]==16120133
        totals[arm]=c
        print(*arm,*(c[k] for k in ("hits","joins","saved_bands","miss","flush","ordinal")))
    money=[]
    for l in "DJ":
        rate,_=p48.audit(w,l)
        code,paid,arcs,prior,base,_=p44.tapes(w,l)
        for arm,c in totals.items():
            pred=p44.paths(code,l,shapes[arm])
            v,d,_=p19.weighted(l,code,paid,pred,prior,arcs)
            el=p14.units(base)-p14.units(sum(v.values(),Counter()))
            work=c["joins"]*(rate["I_net"]+rate["bottom"]+rate["advance"])
            seal=c["saved_bands"]*(rate["shared"]+rate["append"]-rate["branch"])
            tests=14*(c["miss"]+c["flush"]+c["ordinal"])
            gross=el+work+seal
            money.append([l,*arm,*[round(t,3) for t in (el,-d["Ir"]/4,work,seal,gross,tests,gross-tests)]])
    out.mkdir(parents=True)
    fields=sorted(set().union(*(set(v) for v in totals.values())))
    save(out/"observations.tsv",["block","rule","inner",*fields],
         [[b,k,j,*[c[t] for t in fields]] for b,k,j,c in details])
    save(out/"summary.tsv",["rule","inner",*fields],[[*k,*[v[t] for t in fields]] for k,v in totals.items()])
    save(out/"gross.tsv","layout rule inner elim issue I_bottom_advance seal gross decisions left".split(),money)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
