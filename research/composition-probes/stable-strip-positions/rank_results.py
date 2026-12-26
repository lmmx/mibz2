"""Apply the same score once to both contrasts. Never issue a measurement."""
from pathlib import Path
import sys
import csv

from profile import save,sha
from score import training,workers,EVENTS,HERE


def digest(work,arm,out):
    rows,paths=[],[]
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
                assert len(lines)==(1+(232 if source=="wiki" else 136) if suffix else 1)
                rows.append([key,sha(binary.read_bytes()),sha(seen),lines[-1]])
                if not suffix:
                    continue
                blocks=[int(r["block"]) for r in csv.DictReader(oracle.decode().splitlines(),
                             delimiter="\t") if int(r["captured"])]
                assert len(blocks)==len(lines)-1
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
    save(out/"census.tsv",["key","binary_sha256","tsv_sha256","check"],rows)
    save(out/"shadow.tsv","source layout block m bits end hits search_ranks widths".split(),paths)


def main(work,arm,part,out):
    out.mkdir(parents=True,exist_ok=True)
    if part=="proof":
        digest(work,arm,out)
        return
    for ref in ("stock","w1"):
        source=HERE/"results"/("P0" if ref=="stock" else "W1")
        dest=out/("vs-"+ref)
        dest.mkdir(exist_ok=True)
        if part=="training":
            compare=training(out,"DJ",base=source,extra={"setup+edit":["nodes","coordinates","edit"]})
            name="score"
        else:
            assert part=="workers"
            compare=workers(dest,work,arm,"DJ",["train","held","distinct"],control=ref)
            name="worker_score"
        save(dest/(name+".tsv"),["scope","layout","U_"+ref,"U_candidate","ratio",
             "issue_only","double_misses"]+["delta_"+k for k in EVENTS],compare)


if __name__=="__main__":
    work,arm,part,out=sys.argv[1:]
    main(Path(work),arm,part,Path(out))
