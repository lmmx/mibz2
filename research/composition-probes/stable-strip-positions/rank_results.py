"""Apply the same score once to both contrasts. Never issue a measurement."""
from pathlib import Path
import sys
import csv

from profile import save,sha
from score import training,workers,EVENTS,HERE


def digest(work,arm,out):
    rows,paths,seals=[],[],[]
    for source in ("wiki","h06"):
        name="stock" if source=="wiki" else "distinct"
        oracle=(HERE/"results"/(name+".tsv")).read_bytes()
        for d in "DJ":
            for suffix in ("","x"):
                key=f"{arm}{suffix}-{d}-{source}"
                seen=(work/(key+".tsv")).read_bytes()
                assert seen==oracle
                lines=(work/(key+".path")).read_text().splitlines()
                binary=work/"bin"/f"{arm}{suffix}-census-{d}"
                seal=[]
                if suffix and arm=="s10":
                    assert len(lines)%2==1
                    seal=lines[1:-1:2]
                    lines=lines[:-1:2]+lines[-1:]
                assert len(lines)==(1+(232 if source=="wiki" else 136) if suffix else 1)
                rows.append([key,sha(binary.read_bytes()),sha(seen),lines[-1]])
                if not suffix:
                    continue
                blocks=[int(r["block"]) for r in csv.DictReader(oracle.decode().splitlines(),
                             delimiter="\t") if int(r["captured"])]
                assert len(blocks)==len(lines)-1
                if seal:
                    assert len(seal)==len(blocks)
                    for i,t in zip(blocks,seal):
                        tag,*nums=t.split()
                        assert tag=="seal" and len(nums)==4
                        req,hits,removed,scans=map(int,nums)
                        assert req==hits+scans
                        seals.append([source,d,i,req,hits,removed,scans])
                    subset=[t[3:] for t in seals if t[0]==source and t[1]==d
                            and (source!="wiki" or t[2]<217)]
                    print("seal",source,d,len(subset),list(map(sum,zip(*subset))))
                flags=0
                for i,s in zip(blocks,lines[:-1]):
                    tag,*nums=s.split()
                    assert tag=="query" and len(nums)==6
                    flags|=int(nums[-1])
                    paths.append([source,d,i,*map(int,nums)])
                print(source,d,len(blocks),"width mask",flags)
    for source in ("wiki","h06"):
        def seq(layout):
            return [v[2:] for v in paths if v[0]==source and v[1]==layout]
        assert seq("D")==seq("J")
        if seals:
            assert [v[2:] for v in seals if v[:2]==[source,"D"]]==[
                v[2:] for v in seals if v[:2]==[source,"J"]]
    if seals:
        save(out/"seal.tsv","source layout block longs hits saved_bytes scans".split(),seals)
    save(out/"census.tsv",["key","binary_sha256","tsv_sha256","check"],rows)
    save(out/"shadow.tsv","source layout block m bits end hits search_ranks widths".split(),paths)


def main(work,arm,part,out):
    out.mkdir(parents=True,exist_ok=True)
    if part=="proof":
        digest(work,arm,out)
        return
    local=arm in ("l14","l17","l2")
    counts={"train":0,"held":0,"distinct":0}
    if local:
        for src in ("stock","distinct"):
            with (HERE/"results"/(src+".tsv")).open() as stream:
                for r in csv.DictReader(stream,delimiter="\t"):
                    if int(r["captured"]):
                        strips=int(r["strips"])
                        assert 5*strips>=1024
                        split="distinct" if src=="distinct" else "train" if int(r["block"])<217 else "held"
                        counts[split]+=strips
        assert tuple(counts.values())==(375526,378927,435712)
    credit={k:(3-12*.022*4.881)*s for k,s in counts.items()}
    for ref in ("stock","q3" if local else "w1"):
        source=HERE/"results"/("P0" if ref=="stock" else ref.upper())
        dest=out/("vs-"+ref)
        dest.mkdir(exist_ok=True)
        if part=="training":
            compare=training(out,"DJ",credit["train"],base=source,extra={"setup+edit":["nodes","coordinates","edit"]})
            name="score"
        else:
            assert part=="workers"
            compare=workers(dest,work,arm,"DJ",["train","held","distinct"],credit,control=ref)
            name="worker_score"
        save(dest/(name+".tsv"),["scope","layout","U_"+ref,"U_candidate","ratio",
             "issue_only","double_misses"]+["delta_"+k for k in EVENTS],compare)


if __name__=="__main__":
    work,arm,part,out=sys.argv[1:]
    main(Path(work),arm,part,Path(out))
