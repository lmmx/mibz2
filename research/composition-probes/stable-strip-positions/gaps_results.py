"""Compare a changed literal partition with its reference at every ordered boundary."""
from collections import Counter,defaultdict
from pathlib import Path
import csv,sys
import p13
from profile import save,sha
from score import EVENTS,HERE,training,workers


EARLY=("v91","v92")
def control(arm):
    if arm in EARLY: return "h81"
    return "x72" if arm in ("h81","k84") else "f03"


def census(work,arm,out,shadow):
    tables=[]
    totals=defaultdict(Counter)
    records=[]
    detail=[]
    used=[]
    qe=[]
    ticket={int(r['block']):r for r in p13.table("P65/blocks")} if arm in EARLY else {}
    files={arm:"P52" if arm=="c71" else "P53"}
    key={arm:"end" if arm=="c71" else "X72"}
    old=p13.table("Q3/shadow")
    model={int(v["block"]):v for v in p13.table(files[arm]+"/blocks") if v["rule"]==key[arm]}
    ref={(v["source"],v["layout"],int(v["block"])):v for v in p13.table("F03/projection")}
    for source in ("wiki","h06"):
        original=p13.table("stock" if source=="wiki" else "distinct")
        for layout in "DJ":
            prefix=arm+("x" if shadow else "")
            stem=f"{prefix}-{layout}-{source}"
            image=work/"bin"/f"{prefix}-census-{layout}"
            tsv=(work/(stem+".tsv")).read_bytes()
            logs=(work/(stem+".path")).read_text().splitlines()
            if arm in EARLY and shadow:
                items=iter(line for line in logs if line.startswith("early "))
                logs=[line for line in logs if not line.startswith("early ")]
            if arm in ("h81","k84",*EARLY):
                original_stem=stem.replace(arm,control(arm),1)
                assert tsv==(work/(original_stem+".tsv")).read_bytes()
                assert logs==(work/(original_stem+".path")).read_text().splitlines()
            check=logs.pop()
            assert check==next(r["check"] for r in p13.table("Q3/census") if r["key"]==f"q3-{layout}-{source}")
            tables.append([stem,sha(image.read_bytes()),sha(tsv),check])
            if shadow:
                assert tsv==(work/(f"{arm}-{layout}-{source}.tsv")).read_bytes()
            else:
                assert not logs
            it=iter(logs)
            for b,(r,s) in enumerate(zip(original,csv.DictReader(tsv.decode().splitlines(),delimiter="\t"),strict=True)):
                assert int(r["block"])==b
                assert r.keys()==s.keys()
                changed={"steps","nodes","bands","band_cap"}
                assert {k:r[k] for k in r if k not in changed}=={k:s[k] for k in s if k not in changed},(stem,b)
                if r["captured"]=="0":
                    assert s==r
                    continue
                assert all(int(s[k])<=int(r[k]) for k in changed)
                split="distinct" if source=="h06" else ("train" if b<217 else "held")
                workrow={k:int(s[k]) for k in ("nodes","steps","bands")}
                cost={"fewer_"+k:int(r[k])-v for k,v in workrow.items()}
                basic=dict(blocks=1,strips=int(s["strips"]),**workrow,**cost,
                           smaller_cap=int(s["band_cap"])<int(r["band_cap"]),edges=int(s["m"]))
                if split=="train":
                    a=model[b]
                    if arm!="c71":
                        assert all(v==int(a[k]) for k,v in workrow.items())
                    else:
                        assert workrow["nodes"]==int(a["slots"]) and workrow["steps"]==int(a["steps"])
                        assert cost["fewer_bands"]==int(a["saved_bands"])
                if shadow:
                    if arm in EARLY:
                        _,*w=next(items).split()
                        cnt,tail,mark,jump=map(int,w)
                        assert cnt<=int(r["strips"]) and tail in (0,1) and cnt+tail>0
                        assert 0<=jump<=mark<=int(r['strips'])
                        if arm=="v91": assert mark==jump==0
                        if split=="train":
                            t=ticket[b]
                            assert [cnt,tail]==[int(t[k]) for k in ("entries","tail")]
                            if arm=="v92":
                                assert [mark,jump]==[int(t[k]) for k in ("markers","jumps")]
                        qe.append([source,layout,b,split,cnt,tail,mark,jump])
                    tag,*state=next(it).split()
                    line,*geometry=next(it).split()
                    label,*resolution=next(it).split()
                    desc,*answer=next(it).split()
                    assert (tag,line,label,desc)==("projection","gaps","resolved","query")
                    prev,nodes,live,common,skip,longest=map(int,geometry)
                    ok,probes,pos,pending,active=map(int,state)
                    projected,packets,placed,suffix,interior,count=map(int,resolution)
                    assert (prev,nodes,count)==(int(r["nodes"]),workrow["nodes"],workrow["nodes"])
                    assert (packets,placed,projected)==(pending*ok,pos*ok,ok)
                    if arm=="c71":
                        assert nodes-live==cost["fewer_steps"]
                    else: assert nodes==live
                    if arm=="c71": assert prev-live==2*cost["fewer_steps"]-common
                    prior=ref[source,layout,b]
                    assert list(map(int,state))==[int(prior[k]) for k in ("ok","probes","positions","ranges","active_max")]
                    assert [suffix,interior]==[int(prior[k]) for k in ("suffix","interior")]
                    if split=="train":
                        if arm!="c71": assert [common,skip]==[int(a["C"]),int(a["removed_mass"])]
                        else: assert [live,common,skip,longest]==[int(a[k]) for k in ("nodes","groups","mass","width")]
                    stats=list(map(int,answer))
                    assert stats[0]==int(s["m"])
                    used.append([source,layout,b,*stats])
                    additional=dict(projected=ok,hits=stats[3],live=live,common=common,
                                    removed_rows=skip,unused=nodes-live,blocks_skipped=int(skip==0))
                    basic.update(additional)
                    detail.append([source,layout,b,*additional.values(),longest,probes,pos,packets])
                totals[layout,split].update(basic)
                records.append([source,layout,b,*basic.values()])
            assert next(it,None) is None
            if arm in EARLY and shadow: assert next(items,None) is None
            print(stem,check)
    save(out/("control.tsv" if shadow else "census.tsv"),"key binary_sha256 tsv_sha256 check".split(),tables)
    if shadow:
        assert used==[[r["source"],r["layout"]]+[int(v) for v in list(r.values())[2:]] for r in old]
        if arm in EARLY:
            assert len(qe)==2*368
            assert [r[:1]+r[2:] for r in qe if r[1]=="D"]==[r[:1]+r[2:] for r in qe if r[1]=="J"]
            save(out/"ticket.tsv","source layout block split visits tail markers jumps".split(),qe)
        save(out/"gaps.tsv",["source","layout","block",*additional,"longest","probes","positions","packets"],detail)
        save(out/"shadow.tsv",list(old[0]),used)
    for case,c in totals.items():
        print(*case,*c.values())
    for split in ("train","held","distinct"):
        assert totals["D",split]==totals["J",split]
    save(out/("checks.tsv" if shadow else "blocks.tsv"),["source","layout","block",*basic],records)
    save(out/("proof.tsv" if shadow else "sums.tsv"),["layout","slice",*basic],
         [[*key,*[v[k] for k in basic]] for key,v in totals.items()])


def main(work,arm,part,out):
    assert arm in ("x72","c71","h81","k84",*EARLY)
    out.mkdir(parents=True,exist_ok=True)
    if part in ("proof","census"):
        return census(work,arm,out,part=="proof")
    cuts={"bottom+seal":["bottom","seal"],
        "through-edit":["coordinates","nodes","eliminate","bottom","seal","wire","edit"]}
    for ctrl in ("stock",control(arm)):
        parent=HERE/"results"/("P0" if ctrl=="stock" else ctrl.upper())
        dest=out/("vs-"+ctrl)
        dest.mkdir(exist_ok=True)
        credit={v["slice"]:(3-12*.022*4.881)*int(v["strips"]) if ctrl=="stock" else 0
                for v in p13.table(arm.upper()+"/sums") if v["layout"]=="D"}
        assert len(credit)==3
        if part=="training":
            values=training(out,"DJ",credit["train"],base=parent,extra=cuts)
            name="score"
        else:
            assert part=="workers"
            values=workers(dest,work,arm,"DJ",["train","held","distinct"],credit,control=ctrl)
            name="worker_score"
        save(dest/(name+".tsv"),["scope","layout","U_"+ctrl,"U_candidate","ratio",
             "issue_only","double_misses"]+["delta_"+k for k in EVENTS],values)

if __name__=="__main__":
    w,arm,part,out=sys.argv[1:]
    main(Path(w),arm,part,Path(out))
