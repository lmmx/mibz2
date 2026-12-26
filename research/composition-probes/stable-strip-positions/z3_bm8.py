"""Attribute the unexpected BM8 drift without running the kernels again."""
import csv
from pathlib import Path
import sys
import p4
from profile import save

HERE=Path(__file__).resolve().parent


def main(work,out):
    rows,sizes=[],[]
    for l in "DJ":
        counts={}
        for arm,src in (("stock","P0"),("z3","Z3")):
            ref=HERE/"results"/src
            with (ref/"arcs.tsv").open() as f:
                amt, = [int(r["Ir"]) for r in csv.DictReader(f,delimiter="\t")
                        if r["layout"]==l and r["arc"]=="eliminate"]
            counts[arm],_,_ = p4.classify(work,l,arm,"bm8",amt)
            for mode in ("sim","worker"):
                machine = p4.asm(work/f"{arm}-{mode}-{l}.asm",p4.HOT["bm8"])
                sizes.append([l,arm,mode,len(machine),max(machine)-min(machine),
                              sum(p4.category(op,args)=="stack_operand" for op,args in machine.values())])
        keys=sorted(set(counts["stock"])|set(counts["z3"]))
        diff = {k:counts["z3"][k]-counts["stock"][k] for k in keys}
        print(l,sum(diff.values()),diff["stack_operand"],diff["child"])
        for k in keys:
            rows.append([l,k,counts["stock"][k],counts["z3"][k],diff[k]])
    print(sizes)
    save(out/"bm8.tsv",["layout","class","stock","z3","extra"],rows)
    save(out/"bm8_size.tsv",["layout","arm","mode","instructions","last_offset","stack"],sizes)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
