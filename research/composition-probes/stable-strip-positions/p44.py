"""P44. Reconstruct old control PCs before pricing exact one-empty claims."""
from collections import Counter,defaultdict
from pathlib import Path
import sys

import p4,p5,p13,p14,p17,p19,p41,p43
from inventory import blocks
from profile import save,sha
from score import EVENTS

# F03 listings split the two width comparisons on wx and wy.
BRANCH={
 "D":(52,295,326,(58,66,99,103,105,107,118,141,165,176,178,200,234,254,265,267,287)),
 "J":(54,300,331,(60,68,101,106,108,111,122,145,169,180,182,204,238,259,270,272,292)),
}


def paths(code,l,freq):
    start,stop,ret,branches=BRANCH[l]
    counts=defaultdict(Counter)
    index={k:i for i,k in enumerate(code)}
    items=list(code.items())
    assert items[ret-1][1][0]=="ret"
    for i in [*range(start),*range(stop,ret)]:
        counts[items[i][0]]["fixed"]=117
    for (tag,cmp,adj,bigx,bigy,last),n in freq.items():
        choices=dict(zip(branches,(
            False,True,tag in ("exact","partial","empty_x"),tag=="empty_y",
            bigy,bigx,False,cmp>=0,adj,cmp<0,cmp==0,adj,adj,cmp>=0,last,True,cmp<0),strict=True))
        i=start
        for count in range(150):
            pc,(op,args)=items[i]
            counts[pc][tag]+=n
            if op.startswith("j") and (op=="jmp" or choices[i]):
                i=index[int(args.split()[0],16)]
            else:
                i+=1
            if i in (start,stop):
                break
        assert i==(stop if last else start)
    return counts


def tapes(w,l):
    stem=w/("f03-sim-"+l)
    path=Path(str(stem)+"-wiki-217.cg")
    row,=[r for r in p13.table("F03/inputs") if r["layout"]==l]
    assert sha(path.read_bytes())==row["simulation_sha256"]
    code=p4.asm(stem.with_suffix(".asm"),p4.HOT["bm8"])
    ref,=[r for r in p13.table("F03/sizes") if r["layout"]==l and r["mode"]=="sim" and r["arm"]=="f03" and r["fn"]=="bm8"]
    assert sha("".join(p17.relative_text(code)).encode())==ref["normalized_sha256"]
    costs,calls,_=p14.read(path,p4.HOT["bm8"])
    control=Counter()
    for r in p13.table("P19/shapes"):
        if r["projection"]=="stock":
            key=(r["class"],int(r["compare"]),*(r[k]=="True" for k in ("adjacent","big_x","big_y","last")))
            control[key]+=int(r["count"])
    assert sum(control.values())==1299259
    check=paths(code,l,control)
    members,delta,live=p19.weighted(l,code,costs,check,check,calls)
    actual,=[p41.values(r) for r in p13.table("F03/parts") if r["layout"]==l and r["stage"]=="eliminate"]
    total=sum(members.values(),Counter())
    assert all(abs(total[k]-actual[k])<.001 for k in EVENTS),(total,actual)
    return code,costs,calls,check,actual,control


def variants(raw,n,m):
    gaps,hits,claims=p43.prepare(raw,n,m)
    def aligned(h):
        g,i=gaps[0][h[2]],gaps[1][h[3]]
        return g.start==i.start or g.end==i.end
    def pick(holes,side=None):
        return gaps,holes,claims if side is None else [x for x in claims if x[3]==side]
    joint=pick(hits)
    yield "exact_gi","gi",pick([h for h in hits if h[-1]])
    yield "aligned_gi","gi",pick([h for h in hits if aligned(h)])
    for name in ("gi","contained","disjoint","early"):
        yield name,name,joint
    for lab,sel in [("GS",0),("SI",1),("both",None)]:
        for holes,fixed in (([],"bare"),(hits,"gi")):
            if sel is None and holes:
                continue
            yield fixed+"_"+lab,"early",pick(holes,sel)
    yield "aligned_both","early",pick([h for h in hits if aligned(h)])


def shape_data(work):
    shapes=defaultdict(Counter)
    totals=defaultdict(Counter)
    ref={int(r["block"]):r for r in p13.table("P43/blocks") if r["rule"]=="gi"}
    for r,thin,thick,rows,strips in blocks(work/"stock.trace",217):
        raw,_=p5.endpoints(r,thin,rows,strips)
        n,m=r["n"],r["m"]
        base=[]
        for x,y,width,a in raw:
            base.append((x+width,y+width,width,bytes([a])))
        for t,gs in enumerate(p43.prepare(raw,n,m)[0]):
            for g in gs:
                width=g.end-g.start
                a,b=g.end,g.dest+width
                base.append((a,b,width,b"") if t==0 else (b,a,width,b""))
        pieces,writes=[],[]
        old,_=p5.induction(base,n,m,thin,n,pieces,writes)
        assert sha(repr(pieces).encode())==ref[r["block"]]["pieces_sha256"]
        writes=[v[:4] for v in writes if v[2] and v[3]]
        for name,rule,prepared in variants(raw,n,m):
            at,edges,v=p43.project(raw,n,prepared,rule)
            assert v["live_rows"]>0
            now,calls=[],[]
            cost,_=p5.induction(edges,at(n),m,thin,n,now,calls)
            assert now==pieces and cost["put"]==old["put"] and cost["prefix"]==old["prefix"]
            assert [(at(d),w,a,b) for d,w,a,b in writes]==[v[:4] for v in calls if v[2] and v[3]]
            weighted=[(x,y,w,len(word)) for x,y,w,word in edges]
            freq=p19.classes(weighted,at(n),set())
            assert cost["steps"]==sum(freq.values()) and cost["bands"]==r["bands"]
            shapes[name].update(freq)
            totals[name].update(v)
    return shapes,totals


def main(work,out):
    paid={l:tapes(work,l) for l in "DJ"}
    variants,totals=shape_data(work)
    costs,summary,pc=[],[],[]
    for l,(code,log,calls,ref,actual,orig) in paid.items():
        old=p14.units(actual)
        by={"stock":orig,**variants}
        for name,freq in by.items():
            pred=paths(code,l,freq)
            members,delta,positions=p19.weighted(l,code,log,pred,ref,calls)
            if name=="stock":
                pc.extend([[l,addr-min(code),code[addr][0],n] for addr,n,_ in positions])
            total=sum(members.values(),Counter())
            for k in EVENTS:
                assert abs(total[k]-actual[k]-delta[k])<.001
            u=p14.units(total)
            issue=-delta["Ir"]/4
            vv=totals[name]
            terms=[old,u,old-u,(old-u)/375526,issue,2*(old-u)-issue,-delta["Bcm"]]
            counts=Counter()
            for (kind,cmp,*_),n in freq.items():
                counts[cmp]+=n
                if kind=="both":
                    counts["both",cmp]+=n
            assert sum(counts["both",i] for i in (-1,0,1))==809619
            row=[l,name,vv["gi"],vv["GS"],vv["SI"],vv["nodes"] if name!="stock" else 886466,
                 sum(freq.values()),*[counts[i] for i in (-1,0,1)],
                 *[counts["both",i] for i in (-1,0,1)],*[round(h,3) for h in terms]]
            print(l,name,*row[13:17])
            summary.append(row)
            for tag,c in members.items():
                costs.append([l,name,tag,round(p14.units(c),3),*[round(c[k],3) for k in EVENTS]])
    out.mkdir(parents=True)
    save(out/"summary.tsv","layout rule GI GS SI nodes steps lt eq gt both_lt both_eq both_gt old_U new_U saved per_strip issue twice_misses fewer_Bcm".split(),summary)
    save(out/"groups.tsv",["layout","rule","tag","U",*EVENTS],costs)
    save(out/"pc.tsv","layout offset op visits".split(),pc)
    save(out/"shapes.tsv","rule tag cmp adjacent bigx bigy last count".split(),
         [[name,*k,n] for name,freq in variants.items() for k,n in sorted(freq.items())])


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
