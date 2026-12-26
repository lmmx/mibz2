"""Check construction counters and isolate the new nested finish without double counting."""
from collections import Counter
import csv
from pathlib import Path
import sys

import p4,p13,p14,p17
from profile import LABEL,arcs,save,sha,stages,subtract
from score import training,workers,EVENTS,HERE


def basic(work,arm,out,shadow):
    rows,allocations,paths,details=[],[],[],[]
    for src,reference in (("wiki","stock"),("h06","distinct")):
        original=p13.table(reference)
        expected=[int(r["block"]) for r in original if int(r["captured"])]
        for d in "DJ":
            key=arm+("x" if shadow else "")
            name=key+"-"+d+"-"+src
            path=work/(name+".tsv")
            with path.open() as f:
                records=list(csv.DictReader(f,delimiter="\t"))
            checks=(work/(name+".path")).read_text().splitlines()
            check=checks.pop()
            assert int(check.split()[0])==len(original)
            binary=work/"bin"/(key+"-census-"+d)
            rows.append([name,sha(binary.read_bytes()),sha(path.read_bytes()),check])
            peak=Counter()
            for before,after in zip(original,records,strict=True):
                assert list(before)==list(after)
                for field in before:
                    if field in ("edge_cap","band_cap"):
                        peak["old_"+field]=max(peak["old_"+field],int(before[field]))
                        peak[field]=max(peak[field],int(after[field]))
                    else:
                        assert before[field]==after[field],(name,before["block"],field)
                if int(after["attempt"]):
                    allocations.append([src,d,after["block"],before["edge_cap"],after["edge_cap"],
                                        before["band_cap"],after["band_cap"]])
            print(name,len(records),len(expected),dict(peak))
            if not shadow:
                assert not checks
                continue
            assert len(checks)==2*len(expected)
            assert path.read_bytes()==(work/(arm+"-"+d+"-"+src+".tsv")).read_bytes()
            summary=Counter()
            for i,a,b in zip(expected,checks[::2],checks[1::2],strict=True):
                tag,*v=a.split()
                assert tag=="order" and len(v)==8
                vals=list(map(int,v))
                details.append([src,d,i,*vals])
                used,n,groups,extensions,over,maximum,length,cap=vals
                tag,*v=b.split()
                assert tag=="query" and len(v)==6
                paths.append([src,d,i,*map(int,v)])
                if src=="wiki" and i<217:
                    summary.update(used=used,pieces=n,groups=groups,extra=extensions,
                                   cross=over)
            print("training",name,dict(summary))
    old=p13.table("Q3/shadow")
    if shadow:
        assert paths==[[r["source"],r["layout"]]+[int(v) for v in list(r.values())[2:]]
                       for r in old]
        for src in ("wiki","h06"):
            assert [r[2:] for r in details if r[:2]==[src,"D"]]==[
                    r[2:] for r in details if r[:2]==[src,"J"]]
        save(out/"shadow.tsv",list(old[0]),paths)
        save(out/"pieces.tsv","source layout block used pieces groups extra crossing highest length band_cap".split(),details)
    else:
        save(out/"reserve.tsv","source layout block old_edge new_edge old_band new_band".split(),allocations)
    save(out/("control.tsv" if shadow else "census.tsv"),
         ["key","binary_sha256","tsv_sha256","check"],rows)


def stage(work,arm,out):
    raw,parts,audits,inputs,ops,sites=[],[],[],[],[],[]
    LABEL["capture"]+="::<true>"
    LABEL["edit"]+="::<true>"
    LABEL.pop("wire-aa")
    LABEL["prior"]=LABEL["wire"]
    LABEL["wire"]="::terminal::ordered_wire"
    LABEL["reduce"]=">::ordered_reduce"
    for d in "DJ":
        name=f"{arm}-sim-{d}"
        stem=f"{name}-wiki-217"
        data=work/(stem+".cg")
        check=(work/(stem+".check")).read_text().strip()
        assert check==p13.table("Q3/inputs")[0]["check"]
        keys,totals=arcs(data)
        inputs.append([d,sha((work/"bin"/name).read_bytes()),sha(data.read_bytes()),check])
        raw.extend([d,k]+v for k,v in totals.items())
        assert all(not any(totals[k]) for k in ("bottom","prior"))
        assert totals["wire"][0]==totals["reduce"][0]==117
        # In both new candidates the final wire is inside reduction.
        adjusted=dict(totals)
        reduced=subtract(totals["reduce"],totals["wire"])
        adjusted["reduce"]=[totals["reduce"][0],*reduced[1:]]
        stage=stages(adjusted,117,{"bottom":0,"prior":0})
        parts.extend([d,k]+v[1:] for k,v in stage.items())
        listing=work/(name+".asm")
        for fn,label in [(LABEL["eliminate"],"eliminate"),(LABEL["wire"],"wire"),
                         (LABEL["nodes"],"nodes")]:
            machine=p4.asm(listing,fn)
            signed="".join(p17.relative_text(machine))
            cc=Counter()
            hits,children,names=p14.read(data,fn)
            assert sum(hits.values(),Counter())+sum(children.values(),Counter())==Counter(
                    dict(zip(EVENTS,totals[label][1:])))
            for pc,v in hits.items():
                op,args=machine[pc]
                cc["Ir"]+=v["Ir"]
                if "(%rsp" in args: cc["stack"]+=v["Ir"]
                if "%xmm" in args: cc["xmm"]+=v["Ir"]
                if "%ymm" in args: cc["ymm"]+=v["Ir"]
                if v["Bcm"] or label=="wire" and v["Ir"]>=600000:
                    sites.append([d,label,hex(pc),op,args.partition(" <")[0],v["Ir"],v["Bcm"]])
            audits.append([d,label,sha(signed.encode()),len(machine),cc["Ir"],cc["stack"],
                           cc["xmm"],cc["ymm"]])
            if label=="wire":
                freq=Counter()
                for pc,v in hits.items(): freq[machine[pc][0]]+=v["Ir"]
                ops.extend([d,k,n] for k,n in sorted(freq.items()))

    save(out/"arcs.tsv",["layout","arc"]+keys,raw)
    save(out/"parts.tsv",["layout","stage"]+keys[1:],parts)
    save(out/"machine.tsv","layout stage relative_sha256 lines Ir stack xmm ymm".split(),audits)
    save(out/"sites.tsv","layout stage pc op operands Ir Bcm".split(),sites)
    save(out/"ops.tsv","layout op Ir".split(),ops)
    save(out/"inputs.tsv","layout binary_sha256 simulation_sha256 check".split(),inputs)


def main(work,arm,part,out):
    out.mkdir(exist_ok=True,parents=True)
    if part in ("census","proof"):
        basic(work,arm,out,part=="proof")
        return
    if part=="training":
        stage(work,arm,out)
    for ref in ("stock","q3"):
        old=HERE/"results"/("P0" if ref=="stock" else "Q3")
        dest=out/("vs-"+ref)
        dest.mkdir(exist_ok=True)
        if part=="training":
            extra={"bottom+seal+wire":["bottom","seal","wire"],
                   "constructor":["coordinates","nodes","eliminate","bottom","seal","wire"]}
            rows=training(out,"DJ",base=old,extra=extra)
            key="score"
        else:
            assert part=="workers"
            rows=workers(dest,work,arm,"DJ",["train","held","distinct"],control=ref)
            key="worker_score"
        save(dest/(key+".tsv"),["scope","layout","U_"+ref,"U_candidate","ratio",
             "issue_only","double_misses"]+["delta_"+k for k in EVENTS],rows)


if __name__=="__main__":
    work,arm,phase,out=sys.argv[1:]
    main(Path(work),arm,phase,Path(out))
