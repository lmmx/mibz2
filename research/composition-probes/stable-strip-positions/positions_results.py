"""P38-40 built variants. Same input checks for both contrasts, no remeasurement."""
from collections import Counter
from pathlib import Path
import sys
import p13
from profile import save,sha
from score import EVENTS,HERE,training,workers


def census(work,arm,out,shadow):
    rows,paths,detail,counts=[],[],[],[]
    old=p13.table("Q3/shadow")
    geom=p13.by_block("P36/costs")
    for source in ("wiki","h06"):
        oracle="stock" if source=="wiki" else "distinct"
        ref=(HERE/"results"/(oracle+".tsv")).read_bytes()
        expected=[int(r["block"]) for r in p13.table(oracle) if int(r["captured"])]
        for d in "DJ":
            prefix=arm+("x" if shadow else "")
            key=f"{prefix}-{d}-{source}"
            seen=(work/(key+".tsv")).read_bytes()
            assert seen==ref,key
            binary=(work/"bin"/f"{prefix}-census-{d}")
            logs=(work/(key+".path")).read_text().splitlines()
            check=logs.pop()
            assert check==next(r["check"] for r in p13.table("Q3/census") if r["key"]==f"q3-{d}-{source}")
            rows.append([key,sha(binary.read_bytes()),sha(seen),check])
            if not shadow:
                assert not logs
                print(key,check)
                continue
            assert len(logs)==3*len(expected)
            summaries={"all":Counter(),"train":Counter()}
            for i,a,b,c in zip(expected,logs[::3],logs[1::3],logs[2::3],strict=True):
                lo,ok,probes,pos,n,active=a.split()
                tag,*result=b.split()
                label,*query=c.split()
                assert (lo,tag,label)==("projection","resolved","query")
                ok,probes,pos,n,active=map(int,(ok,probes,pos,n,active))
                projected,packets,placed,suffix,interior,nodes=map(int,result)
                assert (projected,packets,placed)==(ok,n*ok,pos*ok)
                assert n<=128 and pos<=4095 and probes<=1024
                assert active<=256 or not ok
                stats=list(map(int,query))
                paths.append([source,d,i,*stats])
                detail.append([source,d,i,ok,probes,pos,n,active,suffix,interior,nodes])
                updates=dict(blocks=1,projected=ok,probes=probes,positions=pos,ranges=n,
                             hits=stats[3],nodes=nodes,suffix=ok*suffix,interior=ok*interior,
                             edges=stats[0],decline=1-ok)
                summaries["all"].update(updates)
                if source=="wiki" and i<217:
                    if ok:
                        v=geom[i]
                        assert [probes,pos,n,stats[3]]==[v[k] for k in ("queries","positions","ranges","hits")],i
                    summaries["train"].update(updates)
            for slice_,summary in summaries.items():
                if summary:
                    print(key,slice_,dict(summary))
                    counts.append([source,d,slice_,*summary.values()])
    if shadow:
        assert paths==[[r["source"],r["layout"]]+[int(v) for v in list(r.values())[2:]]
                       for r in old]
        for src in ("wiki","h06"):
            assert [r[2:] for r in detail if r[:2]==[src,"D"]]==[
                   r[2:] for r in detail if r[:2]==[src,"J"]]
        save(out/"shadow.tsv",list(old[0]),paths)
        save(out/"projection.tsv",
             "source layout block ok probes positions ranges active_max suffix interior nodes".split(),detail)
        save(out/"coverage.tsv",["source","layout","slice",*updates],counts)
    save(out/("control.tsv" if shadow else "census.tsv"),["key","binary_sha256","tsv_sha256","check"],rows)


def main(work,arm,part,out):
    assert arm in ("f01","f03")
    out.mkdir(parents=True,exist_ok=True)
    if part in ("proof","census"):
        return census(work,arm,out,part=="proof")
    counts=Counter()
    for src in ("stock","distinct"):
        for r in p13.table(src):
            if int(r["captured"]):
                split="distinct" if src=="distinct" else "train" if int(r["block"])<217 else "held"
                counts[split]+=int(r["strips"])
    assert counts==Counter(train=375526,held=378927,distinct=435712)
    credit={k:(3-12*.022*4.881)*s for k,s in counts.items()}
    cuts={"seal+edit":["seal","edit"],
          "through-edit":["coordinates","nodes","eliminate","bottom","seal","wire","edit"]}
    for ctrl in ("stock","q3"):
        parent=HERE/"results"/("P0" if ctrl=="stock" else "Q3")
        dest=out/("vs-"+ctrl)
        dest.mkdir(exist_ok=True)
        if part=="training":
            values=training(out,"DJ",credit["train"],base=parent,extra=cuts)
            name="score"
        else:
            assert part=="workers"
            values=workers(dest,work,arm,"DJ",["train","held","distinct"],credit,control=ctrl)
            name="worker_score"
        raw=[]
        for row in values:
            tag,layout,control,candidate=row[:4]
            if part=="training":
                amount=credit["train"] if tag in ("coordinates","setup","through-seal","through-edit","middle") else 0
            else:
                split,scope=tag.split("-")
                amount=credit[split] if scope!="emit" else 0
            if amount:
                raw.append([tag,layout,control,f"{float(candidate)-amount:.2f}",f"{amount:.4f}",
                            f"{(float(candidate)-amount)/float(control):.9f}",row[4]])
        save(dest/(name+".tsv"),["scope","layout","U_"+ctrl,"U_candidate","ratio",
             "issue_only","double_misses"]+["delta_"+k for k in EVENTS],values)
        save(dest/(name+"_bulk.tsv"),["scope","layout","U_"+ctrl,"without_correction",
              "add_back","uncorrected_ratio","ratio"],raw)


if __name__=="__main__":
    work,arm,part,out=sys.argv[1:]
    main(Path(work),arm,part,Path(out))
