"""P74. Attribute frozen width paths by the canonical PC numbers in the two layouts."""
from collections import Counter,defaultdict
from pathlib import Path
import sys

import p4,p13,p14,p17,p19,p44,p56,p67
from profile import save,sha
from score import EVENTS


# Inclusive starts in D image. J adds the listed alignment NOPs. Keep
# a multiply reachable exit at the shared rollover, not multiple times.
BOUND={
 "h81":[(0,"fixed"),(52,"loop"),(67,"dead"),(96,"word"),(104,"inline"),
        (138,"decide"),(142,"lt"),(171,"word"),(173,"decide"),(179,"gt"),
        (209,"eq"),(249,"word"),(251,"decide"),(256,"lt"),(258,"gt"),
        (260,"roll"),(269,"cold"),(284,"decide"),(289,"dead"),(295,"fixed")],
 "q3":[(0,"fixed"),(51,"loop"),(64,"dead"),(92,"word"),(100,"inline"),
       (131,"word"),(136,"decide"),(141,"lt"),(166,"decide"),(167,"gt"),
       (192,"eq"),(225,"roll"),(235,"gt"),(238,"cold"),(249,"dead"),(251,"fixed")],
}
EXTRA={'h81':(11,43,104,109,257),'q3':(11,56,78,92,96,135,188)}
ADJ={'h81':(165,200,234),'q3':(158,183,214)}


def records():
    current=Counter()
    for r in p13.table("P44/shapes"):
        if r["rule"]=="aligned_gi":
            k=(r["tag"],int(r["cmp"]),*(r[f]=="True" for f in ("adjacent","bigx","bigy","last")))
            current[k]+=int(r["count"])
    raw=Counter()
    for r in p13.table("P19/shapes"):
        if r["projection"]=="stock":
            k=(r["class"],int(r["compare"]),*(r[f]=="True" for f in ("adjacent","big_x","big_y","last")))
            raw[k]+=int(r["count"])
    assert sum(raw.values())==1299259 and sum(current.values())==1111450
    result=Counter()
    for r in p13.table("P73/paths"):
        if (r["sample"],r["mode"])!=("training","double"): continue
        tag={"none":"partial","X":"empty_y","Y":"empty_x","both":"both"}[r["operands"]]
        cmp={"lt":-1,"eq":0,"gt":1}[r["compare"]]
        result[tag,cmp,r["adjacent"]=="True",r["big_X"]=="True",r["big_Y"]=="True"]+=int(r["count"])
    ref=Counter()
    for k,n in current.items():
        tag="partial" if k[0]=="exact" else k[0]
        ref[(tag,*k[1:-1])]+=n
    assert ref==result
    return current,raw


def charge(c):
    return sum(p56.components(c))


def costs(work,a,l,what,aligned,original):
    stage=what=="sim"
    stem=f"{a}-{what}-{l}"
    cg=work/(stem+("-wiki-217" if stage else "-train")+".cg")
    if stage:
        pin,=[x for x in p13.table(a.upper()+"/inputs") if x["layout"]==l]
    else:
        table=a.upper()+("/vs-w1/" if a=="q3" else "/vs-x72/")+"worker_inputs"
        pin,=[x for x in p13.table(table) if (x["arm"],x["layout"],x["split"])==(a,l,"train")]
    assert sha(cg.read_bytes())==pin["simulation_sha256"]
    assert sha((work/"bin"/stem).read_bytes())==pin["binary_sha256"]
    asm=p4.asm(work/(stem+".asm"),p4.HOT["bm8"])
    if a=="q3":
        check,=[v["sha256"] for v in p13.table("P17/sizes")
                if (v["layout"],v["arm"],v["mode"])==(l,a,what)]
    else:
        check,=[v["normalized_sha256"] for v in p13.table("H81/sizes")
                if (v["layout"],v["arm"],v["mode"],v["fn"])==(l,a,what,"bm8")]
    assert sha("".join(p17.relative_text(asm)).encode())==check
    ops,calls,names=p14.read(cg,p4.HOT["bm8"])
    path=p19.paths if a=="q3" else p44.paths
    control=path(asm,l,original if a=="q3" else aligned)
    project=path(asm,l,aligned)
    regions=defaultdict(Counter)
    pcrows=[]
    extra=EXTRA[a] if l=="J" else ()
    for i,(v,(op,arg)) in enumerate(asm.items()):
        m=sum(control[v].values())
        n=sum(project[v].values())
        assert m==ops[v]["Ir"],(a,l,what,i,op,m,n,ops[v]["Ir"])
        if m==0:
            assert not n and not calls[v]["Ir"]
            continue
        k=i-sum(b<i for b in extra)
        if i in extra: assert op.startswith(("nop","data16","xchg"))
        key=next(tag for first,tag in reversed(BOUND[a]) if k>=first)
        assert key!="dead" and n<=m
        c=ops[v].copy()
        if p4.category(op,arg)=="stack_operand": c["stack"]=m
        if calls[v]["Ir"]:
            assert key=="cold" and m==n and op.startswith("call")
            regions["child"].update(calls[v])
        assert a=="q3" or n==m
        regions[key].update(c)
        regions[key]["aligned_Ir"]+=n
        if k in ADJ[a] and i not in extra:
            assert op=="je"
            regions[key]["adj_Bcm"]+=c["Bcm"]
        pcrows.append([a,l,what,hex(v),i,k,key,op,m,n,c["stack"],c["Bcm"],calls[v]["Ir"]])
    total=sum(regions.values(),Counter())
    if stage:
        row,=[v for v in p13.table(a.upper()+"/parts") if (v["layout"],v["stage"])==(l,"eliminate")]
        expected=Counter({e:int(row[e]) for e in EVENTS})
    else:
        _,subs,labels=p14.read(cg,p67.FN)
        expected=sum((x for z,x in subs.items() if labels[z].endswith("::eliminate_narrow_bm8_avx2")),Counter())
    assert all(total[k]==expected[k] for k in EVENTS)
    regions["child"]["aligned_Ir"]=regions["child"]["Ir"]
    regions["updates"]=sum((regions[k] for k in ('lt','eq','gt')),Counter())
    regions["all"]=total
    regions["all"]["aligned_Ir"]+=regions["child"]["Ir"]
    return regions,pcrows


def main(work,out):
    current,raw=records()
    detail=[]
    pcs=[]
    summary=[]
    branch=next(r for r in p13.table("P73/branches") if
                (r["sample"],r["mode"],r["site"])==("training","double","gt_B"))
    sign=round(14*(.7*int(branch["scalar"])+.3*int(branch["history"])),2)
    for l in "DJ":
        for what in ("sim","worker"):
            results={}
            for a in ("h81","q3"):
                parts,pc=costs(work,a,l,what,current,raw)
                pcs+=pc
                for key,x in parts.items():
                    detail.append([a,l,what,key,*[x[k] for k in EVENTS],x["stack"],x["adj_Bcm"],
                                   *p56.components(x),charge(x),x["aligned_Ir"]])
                results[a]=parts
            h,q=results["h81"],results["q3"]
            assert h["all"]["aligned_Ir"]==h["all"]["Ir"]
            up=h["updates"]
            fee=next(v for v in p13.table("H81/parts") if (v["layout"],v["stage"])==(l,"bottom"))
            bottom=charge(Counter({e:int(fee[e]) for e in EVENTS}))
            cheaper=(h["all"]["Ir"]-q["all"]["aligned_Ir"])/4
            row=[l,what,up["Ir"],up["stack"],up["adj_Bcm"],charge(up),
                 *[charge(h[k]) for k in ("lt","eq","gt")],bottom,sign,charge(up)+bottom-sign,
                 q["updates"]["aligned_Ir"],cheaper]
            print(*row)
            summary.append(row)
    out.mkdir(parents=True)
    save(out/"pcs.tsv","arm layout build pc ordinal reference section opcode Ir aligned_Ir stack Bcm child".split(),pcs)
    save(out/"regions.tsv","arm layout build section".split()+EVENTS+
         "stack adj_Bcm issue branch data i1 U aligned_Ir".split(),detail)
    save(out/"summary.tsv",("layout build update_Ir stack adjacent_Bcm updates lt eq gt bottom "+
                           "sign branch_budget q3_update_Ir cheaper").split(),summary)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
