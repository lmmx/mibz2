"""P48. F03 setup and shared literal PC costs, plus changed word decisions."""
from collections import Counter
from pathlib import Path
import sys

import p4,p5,p8,p13,p14,p27,p41,p43,p46,p47
from profile import LABEL,save,sha
from inventory import blocks
from score import EVENTS

# Positive decision, start of old empty path, first common instruction.
GAP={
 "D":((0x88a6b,0x88b10,0x88b1c),(0x88dca,0x88e50,0x88e53)),
 "J":((0x8bd25,0x8bdc0,0x8bdcc),(0x8c08e,0x8c110,0x8c113))}
# Loop start, type choice, append, link advance, end before reserve.
SEAL={"D":(0x7c740,0x7c7ff,0x7cf40,0x7cf89,0x7cfa3),
      "J":(0x7f100,0x7f1c9,0x7f950,0x7f9aa,0x7f9c5)}
T=392872
B=398488


def audit(w,l):
    path=w/f"f03-sim-{l}-wiki-217.cg"
    row,=[r for r in p13.table("F03/inputs") if r["layout"]==l]
    assert sha(path.read_bytes())==row["simulation_sha256"]
    base={r["stage"]:p41.values(r) for r in p13.table("F03/parts") if r["layout"]==l}
    ops,calls,_=p14.read(path,"::position_nodes")
    assert sum(ops.values(),Counter())+sum(calls.values(),Counter())==base["nodes"]
    parts={}
    def region(name,pred,n):
        active=[v for pc,v in ops.items() if pred(pc,v)]
        assert active and all(x["Ir"]==n for x in active)
        parts[name]=(sum(active,Counter()),n)
    for name,num,(test,no,stop) in zip(("G","I"),(265107,245713),GAP[l]):
        region(name,lambda pc,v:test<pc<no,num)
        region(name+"_zero",lambda pc,v:no<=pc<stop,375526-num)
        assert ops[test]["Bc"]==375526
        diff=parts[name][0].copy()
        diff.subtract({k:parts[name+"_zero"][0][k]*num/(375526-num) for k in EVENTS})
        parts[name+"_net"]=(diff,num)
    ops,calls,_=p14.read(path,LABEL["reduce"])
    assert sum(ops.values(),Counter())+sum(calls.values(),Counter())==sum(
        (base[k] for k in ("nodes","eliminate","bottom","seal")),Counter())
    start,choose,append,advance,end=SEAL[l]
    assert ops[choose]["Bc"]==B
    assert all(v["Ir"] in (2,B) for pc,v in ops.items() if start<=pc<=choose)
    # Rare long-word prefix extension before the type test is never literal.
    region("shared",lambda pc,v:start<=pc<=choose and v["Ir"]==B,B)
    region("append",lambda pc,v:append<=pc<advance,B)
    region("advance",lambda pc,v:advance<=pc<end,T)
    parts["decision"]=(ops[choose],B)
    parts["bottom"]=(base["bottom"],T)
    # bottom includes small fixed terms, so limit realisable work separately.
    data={}
    rows=[]
    for k,(v,z) in parts.items():
        u=p14.units(v)
        rows.append([l,k,z,*[round(v[e],5) for e in EVENTS],round(u,5),round(u/z,6),round(v["Ir"]/z,5)])
        data[k]=u/z
    data["branch"]=14*ops[choose]["Bcm"]/B
    return data,rows


def decisions(trace):
    counts={k:Counter() for k in ("old",*p47.CHOICES)}
    ref={(int(r["block"]),r["rule"]):r for r in p13.table("P47/blocks")}
    for r,thin,_,volume,sw in blocks(trace,217):
        raw,_=p5.endpoints(r,thin,volume,sw)
        n,m=r["n"],r["m"]
        prep=p43.prepare(raw,n,m)
        g,i=prep[0]
        _,initial,_=p43.project(raw,n,(prep[0],[],[]),"gi")
        pieces=[]
        p5.induction(initial,n,m,thin,n,pieces)
        order=p8.seal(pieces,thin)
        _,seams,_=p8.cuts(order)
        left,right=p46.spans(g),p46.spans(i)
        for k in counts:
            if k=="old":
                skip=set()
            else:
                live=p47.stream((g,i),left,right,n,k)
                ans=[i[v].dest+i[v].end-i[v].start+m for v,u,found,nxt in live if found]
                skip=set(ans)&seams.keys()
                check=ref[r["block"],k]
                assert len(ans)==int(check["hits"]) and len(skip)==int(check["removed_bands"])
            pred=p27.Branch()
            for a,b,w,t in order:
                if a not in skip:
                    pred(len(t)==1)
            counts[k].update(bands=pred.n,miss=pred.scalar,hist=pred.gshare)
    return counts


def main(w,out):
    decisions_by=decisions(w/"stock.trace")
    by={(r["layout"],r["rule"]):r for r in p13.table("P47/elim")}
    details=[]
    price=[]
    for l in "DJ":
        rates,parts=audit(w,l)
        details.extend(parts)
        fixed=rates["shared"]+rates["append"]-rates["branch"]
        print(l,*(round(rates[k],3) for k in ("G_net","I_net","bottom","advance","branch")),round(fixed,3))
        for r in p13.table("P47/events"):
            k=r["rule"]
            el=float(by[l,k]["saving"])
            def a(key):
                return int(r[key])
            # Common terminal nodes using a retired G still need to
            # be authored. Subtract that replacement from slot credit.
            reduction=a("alloc_saved")-a("reused")
            assert reduction==a("old_I")-a("residual_I")-a("added_C")
            kept=rates["I_net"]*reduction
            savedG=rates["G_net"]*a("removed_G")
            bottom=a("hits")*rates["bottom"]
            seal=a("hits")*rates["advance"]+a("removed_bands")*fixed
            choice=a("removed_bands")*rates["branch"]
            scalar,history=[14*(decisions_by["old"][t]-decisions_by[k][t]) for t in ("miss","hist")]
            # Fixed type misses throughout this budget, alternate
            # proportional and sequence views reported separately.
            old_G=el+bottom+seal+kept
            delayed=old_G+savedG
            marks=14*a("test_equal")
            extra=14*a("deferred")
            row=[l,k,*[round(x,2) for x in (el,kept,savedG,bottom,seal,choice,scalar,history,
                                             old_G,delayed,marks,extra,old_G-marks,delayed-marks-extra)]]
            price.append(row)
            if k=="end_unit":
                print(*row)
    out.mkdir(parents=True)
    save(out/"pcs.tsv",["layout","region","count",*EVENTS,"U","rate","issue"],details)
    save(out/"branches.tsv",["rule","bands","scalar","history"],[[k,c["bands"],c["miss"],c["hist"]] for k,c in decisions_by.items()])
    save(out/"credit.tsv","layout rule elim net_I G bottom seal proportional scalar history keep defer choice advance left_keep left_defer".split(),price)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
