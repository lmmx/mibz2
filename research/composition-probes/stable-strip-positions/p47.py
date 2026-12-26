"""P47. Model the order of positive gaps, one I lookahead and both placements."""
from collections import Counter,defaultdict
from itertools import accumulate
from pathlib import Path
import sys

import p5,p8,p13,p14,p18,p19,p27,p43,p44,p45,p46
from inventory import blocks
from profile import save,sha

CHOICES=("end_unit","start_unit","end_scaled","end_fold2048","end_fold4096","end_catch","single")


def stream(parts,a,b,n,key):
    # Generate the actual G consumption schedule independently of
    # the P46 model, including advancement on misses and end clamps.
    g,i=parts
    curs=0
    previous=False
    trial=-1
    site=int(key!="start_unit")
    index=None
    if "fold" in key:
        mask=int(key.split("fold")[1])-1
        index={(end>>4)&mask:k for k,(start,end) in enumerate(a)}
    for j,y in enumerate(b):
        if index is not None:
            cur=trial+1 if previous else index.get((y[1]>>4)&mask,-1)
        else:
            if key=="end_catch" and not previous:
                while curs+1<len(a) and a[curs][1]<y[1]:
                    curs+=1
            cur=curs
        ok=0<=cur<len(a) and a[cur]==y
        if ok and key=="single":
            ok=g[cur+1].seq==g[cur].seq+1 and i[j+1].seq==i[j].seq+1
        if ok:
            assert not previous or cur==trial+1
        nxt=cur+1 if ok else cur
        if index is None and key!="end_catch" and 0<=cur<len(a):
            d=y[site]-a[cur][site]
            nxt=cur+(0 if d<0 else 1 if d==0 else min(8,2+(d>>8)) if key=="end_scaled" else 2)
        if index is None and key=="end_catch" and not ok and cur==len(a):
            nxt=cur
        # A last-G opening has no valid following L stretch, so
        # retaining the previous witness cannot give a second match.
        curs=min(len(a),nxt)
        previous=ok
        trial=cur
        yield j,cur,ok,curs
    yield len(b),curs,False,len(g)


def skeleton(prepared,key,n):
    (g,i),_,_=prepared
    a,b=p46.spans(g),p46.spans(i)
    dg=[x.end-x.start for x in g]
    di=[y.end-y.start for y in i]
    full_i=sum(di)
    full_g=sum(dg)
    assert full_i==full_g
    c=Counter()
    decisions=defaultdict(p27.Branch)
    paired=[]
    holes={}
    first=last=-1
    last_v=-1
    pending=0
    retire=set()
    touched=Counter()
    top=[]
    bottom=[[] for x in g]
    claims=[]
    alloc=0
    def unpaired_i(v):
        nonlocal alloc
        if di[v]:
            top.append(("I",v,di[v]))
            alloc+=1
    def get(u,v,start):
        # On a start the negative common suffix is the end of G
        # and I. On a finish it is the beginning of both.
        nonlocal alloc
        left,right=dg[u],di[v]
        assert left>0 and right>0 and u not in retire
        # Preceding prefix of G may already be discounted, but a
        # surviving end identifies the very same occupied stretch.
        l,h=max(g[u].start,i[v].start),min(g[u].end,i[v].end)
        z=min(left,right)
        assert h-l==z and (u,v) not in holes
        holes[u,v]=(l,h)
        dg[u]-=z
        di[v]-=z
        over=left>right
        equal=left==right
        c["equal"]+=equal
        c["keep_G"]+=over
        c["keep_I"]+=left<right
        category="open" if start else "close"
        decisions[category+"_diff"](not equal)
        if not equal:
            decisions[category+"_side"](over)
        decisions[category+"_moreG"](over)
        if not over:
            decisions[category+"_lessG"](left<right)
        if not dg[u]:
            retire.add(u)
        if start:
            # Reuse G for the common extent if wholly consumed.
            # If G remains, no I remains and one new slot suffices.
            alloc+=over
            c["reused"]+=not over
        touched[u]+=1
        return z
    # In the deferred-G case the only live G before an encounter is
    # the withheld current one. Output order on that side is all G
    # slots before the current one, plus a finished prefix if any.
    deferred=[]
    monotone=key in ("end_unit","start_unit","end_scaled","single")
    if monotone:
        begun=0
    for v,u,hit,nxt in stream((g,i),a,b,n,key):
        before=alloc
        old=bool(pending)
        if v<len(b):
            decisions["match"](hit)
        decisions["after_hit" if hit else "after_miss"](old)
        decisions["change"](old!=hit)
        decisions["ordinary"](not hit and not old)
        if monotone:
            assert u==begun
        if hit:
            paired.append((u,v))
            if old:
                c["continue"]+=1
                assert u==last+1 and g[u].start==i[v].start and g[u].end==i[v].end
                assert dg[u]==di[v]>0 and (u,v) not in holes
                pending+=dg[u]
                holes[u,v]=(g[u].start,g[u].end)
                dg[u]=di[v]=0
                retire.add(u)
                touched[u]+=1
            else:
                c["open"]+=1
                first=u
                pending=get(u,v,True)
                unpaired_i(v)
            last=u
            last_v=v
        else:
            if old:
                c["close"]+=1
                assert v==last_v+1 and u==last+1
                pending+=get(u,v,False)
                top.append(("C",len(claims),pending))
                bottom[first].append(("R",len(claims),pending))
                claims.append((first,last+1,pending))
                c["max_span"]=max(pending,c["max_span"])
                pending=0
            else:
                c["ordinary"]+=1
            unpaired_i(v)
        assert alloc-before<=1 and alloc<=v+1
        if monotone:
            advance=nxt-begun
            assert advance>=0 and (not hit or advance==1)
            if not hit:
                decisions["progress"](advance!=0)
                if advance:
                    decisions["multi"](advance>1)
                    if advance>1:
                        c["jumping"]+=1
                        c["beyond_two"]+=advance-2
                        for _ in range(advance-2):
                            decisions["more"](True)
                        decisions["more"](False)
                c["advance"+str(min(3,advance))]+=1
            for k in range(begun,nxt):
                if dg[k]:
                    deferred.append((k,dg[k]))
            begun=nxt
    assert not pending and c["open"]==c["close"]
    assert all(v<=2 for v in touched.values())
    assert all(not dg[k] for k in retire)
    assert retire=={k for k,w in enumerate(dg) if w==0}
    assert alloc<=len(i)
    assert sum(w for t,k,w in top)==full_i
    # After reducing original G, every common terminal begins just
    # after its first-G residual. Runs can also share an endpoint G.
    low=[]
    for k,left in enumerate(dg):
        if left:
            low.append(("G",k,left))
        for _,q,w in bottom[k]:
            low.append(("C",q,w))
    assert sum(w for t,k,w in low)==full_g
    if monotone:
        assert deferred==[(k,w) for t,k,w in low if t=="G"]
    def ranks(items):
        seen={}
        cur=0
        for tag,k,w in items:
            if tag=="C":
                seen[k]=cur+w
            cur+=w
        return seen
    aa,bb=ranks(top),ranks(low)
    result=[(aa[k]-full_i,bb[k]-full_g,w,b"") for k,(_,_,w) in enumerate(claims)]
    c.update(hits=len(paired),claims=len(holes),removed_G=len(retire),
             residual_G=sum(bool(w) for w in dg),residual_I=sum(bool(w) for w in di),
             any_second=sum(k==2 for k in touched.values()),
             active_new=alloc,alloc_saved=len(i)-alloc,added_C=len(claims),
             old_G=len(g),old_I=len(i),G_patches=len(retire),
             looked_up=len(b),blocks=1)
    for k,bx in decisions.items():
        for suffix,num in (("calls",bx.n),("miss",bx.scalar),("hist",bx.gshare)):
            c[k+"_"+suffix]=num
    return paired,holes,c,result,top,low


def conditional_layout(block,raw,n,m,thin,data,key,old,order,expected):
    (g,i),overlaps,_=data
    pairs,holes,c,ready,ts,bs=skeleton(data,key,n)
    if key not in ("single","end_catch"):
        site,kind=key.split("_")
        mode="prefer" if "fold" in kind else "single"
        baseline=expected[block,site,kind,mode]
        assert len(pairs)==int(baseline["found"])
        assert len(holes)==int(baseline["claimed"])
        a,b=p46.spans(g),p46.spans(i)
        known={v:u for u,v in enumerate(a)}
        actual={j:known[q] for j,q in enumerate(b) if q in known}
        chosen,_=p46.find(a,b,actual,n,int(site=="end"),kind,mode)
        assert chosen==pairs
    h=[x for x in overlaps if (x[2],x[3]) in holes]
    assert len(h)==len(holes)
    assert all(holes[u,v]==(l,r) for l,r,u,v,_ in h)
    picked=((g,i),h,[])
    at,edges,stats=p43.project(raw,n,picked,"gi")
    common,joined,_=p45.groups(picked,1<<30)
    # P45 also joins a skipped stretch when its neighbours both
    # consume a flank. Our producer never erases an unproved cut.
    assert stats["gap_extra"]==0 and joined["extend"]>=len(pairs)
    c["extra_possible"]=joined["extend"]-len(pairs)
    assert c["extra_possible"]==len(ready)-len(common)
    def starts(items):
        return [(x-w,y-w,w,s) for x,y,w,s in items]
    p45.both_orders(starts(edges[:len(h)]),starts(ready))
    p45.both_orders(starts(ready),starts(common))
    active=ready+edges[len(h):]
    # Compare both complete lists, including every unilateral entry.
    for side,chain in enumerate((ts,bs)):
        live=sorted((x for x in active if x[side]<=0),key=lambda x:x[side])
        assert [(w,t=="C") for t,k,w in chain]==[(x[2],x[1-side]<=0) for x in live]
    assert len(raw)+len(g)+c["active_new"]<=3*len(raw)+2
    assert len(active)==len(raw)+c["residual_G"]+c["residual_I"]+c["added_C"]
    pieces,trace=[],[]
    res,_=p5.induction(active,at(n),m,thin,n,pieces,trace)
    assert [(at(d),w,x,y) for d,w,x,y in order]==[v[:4] for v in trace if v[2] and v[3]]
    p45.both_orders(old,pieces)
    a,b=p8.seal(old,thin),p8.seal(pieces,thin)
    p8.check(a,b)
    assert p8.cuts(a)[0]==p8.cuts(b)[0]
    assert len(old)-len(pieces)==len(pairs)
    assert len(b)==res["bands"] and len(a)-len(b)<=len(pairs)
    assert res["put"]==len(order)
    weighted=[(x,y,w,len(s)) for x,y,w,s in active]
    freq=p19.classes(weighted,at(n),set())
    assert sum(freq.values())==res["steps"]
    c.update(nodes=len(active),pieces=len(pieces),long=sum(len(t)>16 for x,y,w,t in b),
             removed_bands=len(a)-len(b),steps=res["steps"],puts=len(order),
             bytes=res["put_bytes"]+res["prefix"],stale_slots=len(raw)+len(g)+c["active_new"]-len(active),
             extra_unilateral=c["keep_G"]+c["keep_I"])
    assert c["stale_slots"]>=0
    return freq,c


def main(w,out):
    prior={(int(r["block"]),r["site"],r["kind"],r["mode"]):r for r in p13.table("P46/blocks")}
    reference={int(r["block"]):r for r in p13.table("P43/blocks") if r["rule"]=="gi"}
    details=[]
    freq=defaultdict(Counter)
    for r,thin,_,rows,strips in blocks(w/"stock.trace",217):
        raw,_=p5.endpoints(r,thin,rows,strips)
        n,m,block=r["n"],r["m"],r["block"]
        data=p43.prepare(raw,n,m)
        _,initial,_=p43.project(raw,n,(data[0],[],[]),"gi")
        old,calls=[],[]
        p5.induction(initial,n,m,thin,n,old,calls)
        assert sha(repr(old).encode())==reference[block]["pieces_sha256"]
        order=[v[:4] for v in calls if v[2] and v[3]]
        for k in CHOICES:
            f,c=conditional_layout(block,raw,n,m,thin,data,k,old,order,prior)
            details.append((k,block,c))
            freq[k].update(f)
    cols=sorted(set().union(*(set(c) for k,b,c in details)))
    rows=[]
    for k in CHOICES:
        items=[v for name,_,v in details if name==k]
        c=sum(items,Counter())
        c["max_span"]=max(v["max_span"] for v in items)
        assert c["blocks"]==117 and c["puts"]==809619 and c["bytes"]==16120133
        def misses(*kinds):
            return sum(c[x+"_miss"] for x in kinds)
        same=misses("match","after_hit","after_miss",
                    "open_diff","open_side","close_diff","close_side")
        gfirst=misses("match","after_hit","after_miss",
                      "open_moreG","open_lessG","close_moreG","close_lessG")
        forward=misses("progress","multi","more")
        rows.append([k,same,gfirst,forward,*[c[t] for t in cols]])
        print(k,c["hits"],c["nodes"],same,gfirst,forward,c["max_span"])
    sums=[]
    for l in "DJ":
        machine,log,calls,ref,actual,orig=p44.tapes(w,l)
        for name,f in freq.items():
            pred=p44.paths(machine,l,f)
            members,diff,_=p19.weighted(l,machine,log,pred,ref,calls)
            total=sum(members.values(),Counter())
            old=p14.units(actual)
            now=p14.units(total)
            assert all(abs(total[e]-actual[e]-diff[e])<.001 for e in p44.EVENTS)
            amount=old-now
            n=sum(c["hits"] for k,b,c in details if k==name)
            sums.append([l,name,*[round(v,4) for v in (old,now,amount,amount/n,-diff["Ir"]/4,
                            2*amount+diff["Ir"]/4,-diff["Bcm"])]])
            print(l,name,round(amount))
    out.mkdir(parents=True)
    save(out/"events.tsv",["rule","test_equal","test_more","deferred",*cols],rows)
    save(out/"blocks.tsv",["rule","block",*cols],[[k,b,*[c[t] for t in cols]] for k,b,c in details])
    save(out/"elim.tsv","layout rule old new saving per_hit issue twice_misses fewer_Bcm".split(),sums)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
