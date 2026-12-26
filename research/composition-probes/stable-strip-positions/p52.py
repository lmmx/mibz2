"""P52. State transitions in F order; all eligibility, tape and cuts retained."""
from pathlib import Path
from collections import Counter,defaultdict
import sys
import p5,p8,p13,p14,p18,p19,p27,p43,p44,p45,p48,p49,p51
from inventory import blocks
from profile import save,sha

MODES=("end","end_width","end_start","start","start_width")

def decisions(i,hits,ns):
    gaps=[0]*ns
    for b in i:
        if b.seq<ns:
            gaps[b.seq]=1
    runs=[]
    for q,j in hits:
        gaps[i[j].seq]=2
        if runs and runs[-1][-1][1]==j-1:
            runs[-1].append((q,j))
        else:
            runs.append([(q,j)])
    names="""old hit eager flush normal outside inside more repeat once next
             again inner_test after_miss empty_other
             following_positive following_hit following_close endexit""".split()
    sites={k:p27.Branch() for k in names}
    c=Counter()
    local=False
    waiting=False
    skipped=False
    x=0
    for at,t in enumerate(gaps):
        pos=t!=0
        hit=t==2
        inner="inside" if local else "normal"
        sites["old"](pos)
        sites[inner](pos)
        sites["repeat"](pos)
        if local:
            sites["inner_test"](hit)
            if not hit:
                sites["after_miss"](pos)
            if waiting:
                sites["following_positive"](pos)
                if pos: sites["following_hit"](hit)
            else:
                sites["empty_other"](pos)
                if pos: sites["following_close"](hit)
            c["inner_entries"]+=1
        if pos:
            sites["hit"](hit)
            sites["more" if local else "outside"](hit)
            sites["again"](hit)
            sites["eager" if hit else "flush"](local)
            if local and not hit:
                sites["repeat"](True)
                sites["again"](False)
                c["replays"]+=1
            if hit and local:
                c["continued_across_zero"]+=skipped
            if hit:
                c["positive_after_hit"]+=at+1<ns and gaps[at+1]>0
                c["last_entry_hit"]+=at+1==ns
            local=hit
            skipped=False
        elif local:
            skipped=True
        sites["endexit" if local else "next"](at+1==ns)
        waiting=hit
        x+=1
    assert x==ns
    c["closed_end"]=local
    assert c["replays"]+c["closed_end"]==len(runs)
    # A run dispatch jumping into an inner while-vs-tail moves the
    # first hit to the inner header with a known true result.
    for k,row in enumerate(runs):
        sites["once"](True)
        for _ in row[1:]:
            sites["once"](True)
        if k+1<len(runs) or not local: sites["once"](False)
    for metric,label in (("scalar",""),("gshare","_h"),("n","_n")):
        def score(names):
            return sum(getattr(sites[k],metric) for k in names.split())
        old=score("old")
        c["original"+label]=old
        c["choice"+label]=score("hit")
        c["delayed"+label]=score("hit flush")
        c["eager_branch"+label]=score("hit eager")
        c["nested"+label]=score("normal outside inside more")-old
        c["nested_header"+label]=score("normal outside inside once")-old
        c["nested_hit"+label]=score("normal outside inner_test after_miss")-old
        c["fast_next"+label]=score("normal outside following_positive following_hit empty_other following_close")-old
        c["replay"+label]=score("repeat again")-old
        c["end_tests"+label]=score("next endexit")
        c["enter"+label]=score("normal outside")
        c["continue"+label]=score("inside more")
    return runs,c


def proof(w):
    ref={int(r["block"]):r for r in p13.table("P43/blocks") if r["rule"]=="gi"}
    pred={(int(r["block"]),r["key"]):r for r in p13.table("P51/blocks") if r["init"]=="1" and r["step"]=="2"}
    for r,thin,_,vol,sw in blocks(w/"stock.trace",217):
        raw,_=p5.endpoints(r,thin,vol,sw)
        n,m,b,ns=r["n"],r["m"],r["block"],len(raw)
        g,i=[p18.gaps(raw,t,n,m) for t in range(2)]
        _,initial,_=p43.project(raw,n,((g,i),[],[]),"gi")
        pieces,log=[],[]
        old,_=p5.induction(initial,n,m,thin,n,pieces,log)
        assert sha(repr(pieces).encode())==ref[b]["pieces_sha256"]
        order=[v[:4] for v in log if v[2] and v[3]]
        sealed=p8.seal(pieces,thin)
        for k in MODES:
            hits,c=p51.locate(g,i,ns,k,2,1)
            groups,branches=decisions(i,hits,ns)
            c.update(branches)
            check=pred[b,k]
            assert all(c[j]==int(check[j]) for j in ("groups","hits","width","over","replaced","joins","mass","chain"))
            assert c["choice"]==int(check["match"]) and c["delayed"]==int(check["match"])+int(check["flush"])
            assert c["eager_branch"]==int(check["match"])+int(check["open"])
            assert c["original"]==int(check["old"]) and c["closed_end"]==(check["end_live"]=="True")
            joint=p49.ordered(g,i,groups,ns,c,m)
            for z,run in zip(joint,groups,strict=True):
                first=i[run[0][1]]
                last=i[run[-1][1]]
                assert last.dest+last.end-last.start-first.dest==z[2]
            actual=[(g[u].start,g[u].end,u,v,True) for u,v in hits]
            at,edges,_=p43.project(raw,n,((g,i),actual,[]),"gi")
            active=joint+edges[len(hits):]
            assert len(active)==r["nodes"]-len(hits)-c["joins"]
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
            c.update(nodes=len(active),saved_bands=len(sealed)-len(result),strips=ns,
                     steps=after["steps"],puts=after["put"],bytes=after["put_bytes"]+after["prefix"])
            weighted=[(x,y,w,len(t)) for x,y,w,t in active]
            yield b,k,c,p19.classes(weighted,at(n),set())


def main(w,out):
    details=[]
    totals=defaultdict(Counter)
    mix=defaultdict(Counter)
    for b,k,c,freq in proof(w):
        mix[k].update(freq)
        v=totals[k]
        mx={t:max(v[t],c[t]) for t in ("width","chain")}
        v.update(c)
        for t in mx: v[t]=mx[t]
        details.append([b,k,c])
    money=[]
    for k,c in totals.items():
        assert c["strips"]==375526 and c["blocks"]==117 and c["puts"]==809619 and c["bytes"]==16120133
        print(k,*(c[t] for t in ("hits","joins","continued_across_zero","replays","choice","delayed","nested","nested_header","nested_hit","fast_next","nested_h","replay")))
    for l,(start,end) in zip("DJ",((0x88db0,0x88e9d),(0x8c070,0x8c163))):
        rate,_=p48.audit(w,l)
        ops,_,_=p14.read(w/f"f03-sim-{l}-wiki-217.cg","::position_nodes")
        test,_,install=p48.GAP[l][1]
        assert ops[test]["Bc"]==375526
        parts=[v for pc,v in ops.items() if start<=pc<test or install<=pc<=end]
        assert all(v["Ir"]==375526 for v in parts)
        common=sum(parts,Counter())
        cost=p14.units(common)/375526
        entry=sum(v["Ir"] for pc,v in ops.items() if start<=pc<test)//375526
        code,paid,arcs,prior,base,_=p44.tapes(w,l)
        for k,c in totals.items():
            fit=p44.paths(code,l,mix[k])
            v,_,_=p19.weighted(l,code,paid,fit,prior,arcs)
            elim=p14.units(base)-p14.units(sum(v.values(),Counter()))
            issue=c["joins"]*27/4
            bottom=c["joins"]*(rate["bottom"]+rate["advance"])
            seal=c["saved_bands"]*(rate["shared"]+rate["append"]-rate["branch"])
            header=c["replays"]*entry/4
            reread=c["replays"]*cost
            net=elim+issue+bottom+seal
            money.append([l,k,entry,len(parts),*[round(z,3) for z in (cost,header,reread,elim,issue,bottom,seal,net,
                        net-14*c["nested"],net-14*c["fast_next"])]])
        print(l,len(parts),cost,money[-len(totals)])
    out.mkdir(parents=True)
    fields=sorted({k for c in totals.values() for k in c})
    save(out/"summary.tsv",["rule",*fields],[[k,*[c[f] for f in fields]] for k,c in totals.items()])
    save(out/"blocks.tsv",["block","rule",*fields],[[b,k,*[c[f] for f in fields]] for b,k,c in details])
    save(out/"gross.tsv","layout rule entry_ir common_ir common_U repeated_entry repeated_all elim issue bottom_advance seal total after_nested after_next".split(),money)

if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
