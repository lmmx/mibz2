"""P32. Direct scan costs and negative-certificate allowances on D/J Q3 profiles."""
from collections import Counter
from pathlib import Path
import sys

import p13,p14
from p23 import one
from profile import LABEL,save,sha
from score import EVENTS

CUT={"D":(0x7c1f6,0x7c200,0x7c2f2,0x87e60,0x87ee9,0x87f65),
     "J":(0x7ebac,0x7ebb6,0x7eca8,0x8b050,0x8b0d9,0x8b15c)}


def lookup(path,l):
    return [r for r in p13.table(path) if r["layout"]==l]


def budget(work,l):
    stem=work/("q3-sim-"+l)
    profile=Path(str(stem)+"-wiki-217.cg")
    assert sha(profile.read_bytes())==lookup("Q3/inputs",l)[0]["simulation_sha256"]
    decision,test,end,body,last,ret=CUT[l]
    base={r["stage"]:Counter({k:int(r[k]) for k in EVENTS}) for r in lookup("Q3/parts",l)}
    v,c,n=p14.read(profile,LABEL["reduce"])
    total=sum(v.values(),Counter())+sum(c.values(),Counter())
    assert total==sum((base[k] for k in ("nodes","eliminate","bottom","seal")),Counter())
    # Inline length, then the predicate through the conditional jump
    # preceding the append. Include local spills. No interior push.
    parts={"length":Counter(),"inline":Counter(),"body":Counter(),"tail":Counter()}
    for pc,delta in v.items():
        if decision<=pc<end:
            assert delta["Ir"]==(124220 if pc<test else 53751)
            parts["length" if pc<test else "inline"].update(delta)
    scan="::scan_long_word_flags"
    u,callees,_=p14.read(profile,scan)
    assert not callees
    arc,=[c[pc] for pc,fn in n.items() if fn.endswith(scan)]
    assert arc==sum(u.values(),Counter())
    assert (u[body]["Ir"],u[last]["Ir"])==(232103,30627)
    for pc,delta in u.items():
        if body<=pc<ret:
            parts["body" if pc<last else "tail"].update(delta)
    parts["rest"]=base["seal"].copy()
    for p in ("length","inline","body","tail"):
        parts["rest"].subtract(parts[p])
    assert min(parts["rest"].values())>=0
    return parts


def main(work,out):
    out.mkdir(parents=True,exist_ok=False)
    v=p13.by_block("P30/counts")
    g=p13.by_block("P16/sizes")
    join=p13.by_block("P31/joins")
    assert set(v)==set(g)==set(join)
    groups={"all":list(v)}
    for method in ("middle","triple","full"):
        groups[method]=[i for i in v if not join[i][method]]
    # 13-stride groups including the overlapping tail. Use an exposure
    # ratio even though early-exit counts are not known per block.
    def sum_at(which):
        pieces=Counter()
        for i in which:
            inline=v[i]["bands"]-p1[i]["literal"]-g[i]["long"]-p13len[i]
            pieces.update(length=inline,inline=v[i]["scan_inline"],body=g[i]["w13"]-g[i]["long"],
                          tail=g[i]["long"])
        return pieces
    p1={i:{} for i in v}
    p13len={}
    # Literal and duplicate counts depend on seam splitting and dictionary reuse.
    # Read their corresponding entries directly on P11.
    import p11
    old=p13.by_block("P3")
    trace=work/"p11.trace"
    assert sha(trace.read_bytes())==p13.table("P11/inputs")[0]["trace_sha256"]
    with trace.open("rb") as f:
        r=p11.Reader(f)
        for i in v:
            b=p11.Block(r,old[i])
            p1[i]["literal"]=sum(code<256 for _,_,code in b.bands)
            p13len[i]=sum(b.words[code][0]>16 for _,_,code in b.bands)-g[i]["long"]
        assert not f.read(1)
    assert sum(p13len.values())==20285
    sizes={k:sum_at(ids) for k,ids in groups.items()}
    assert sizes["all"]==dict(length=124220,inline=53751,body=232431,tail=30691)
    rows=[]
    allowances=[]
    for l in "DJ":
        parts=budget(work,l)
        gate=.0015*one("Q3/vs-w1/worker_score","U_candidate",layout=l,scope="train-total")
        drift=sum(int(r["b4-w1"]) for r in lookup("P17/bm8",l))/4
        for key,d in parts.items():
            rows.append([l,key,*[d[e] for e in EVENTS],p14.units(d)])
        for mode,counts in sizes.items():
            credit={k:p14.units(parts[k])*n/sizes["all"][k] for k,n in counts.items()}
            common=credit["body"]+credit["tail"]
            gross=common+credit["inline"]+credit["length"]
            allowances.append([l,mode,len(groups[mode]),*counts.values(),
                               *[round(x,2) for x in (common,credit["inline"],credit["length"],
                                                     gross,gate,drift,gross-gate,
                                                     common-gate,gross-gate-drift)]])
            print(*allowances[-1])
    save(out/"budget.tsv",["layout","part",*EVENTS,"U"],rows)
    save(out/"allowances.tsv",
         "layout mode blocks lengths tests full_groups tail_groups long_U inline_U length_U gross gate drift left long_only after_drift".split(),allowances)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
