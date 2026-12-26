"""One assembly census of four already measured forms of the common BM8 function."""
import csv
import hashlib
from pathlib import Path
import re
import sys

import p4
from profile import save


def relative_text(machine):
    order = {pc:n for n,pc in enumerate(machine)}
    first=min(order)
    for pc,(op,args) in machine.items():
        args=args.partition("#")[0].strip()
        if op.startswith(("j","call")):
            m=re.fullmatch(r"([0-9a-f]+) <(.*)>",args)
            if m:
                address=int(m[1],16)
                args=(f"insn {order[address]}" if address in order else m[2])
        args=re.sub(r"-?0x[0-9a-f]+\(%rip\)","REL(%rip)",args)
        yield f"{pc-first:04x} {op} {args}\n"


def main(work,out):
    sizes,rows=[],[]
    for layout in "DJ":
        details={}
        for arm in ("w1","q3","z3","b4"):
            with (p4.BASE/arm.upper()/"arcs.tsv").open() as stream:
                total,=[int(r["Ir"]) for r in csv.DictReader(stream,delimiter="\t")
                        if r["layout"]==layout and r["arc"]=="eliminate"]
            cnt,_,_=p4.classify(work,layout,arm,"bm8",total)
            details[arm]=cnt
            for mode in ("sim","worker"):
                code=p4.asm(work/f"{arm}-{mode}-{layout}.asm",p4.HOT["bm8"])
                digest=hashlib.sha256("".join(relative_text(code)).encode()).hexdigest()
                sizes.append([layout,arm,mode,len(code),max(code)-min(code),
                              sum(p4.category(op,a)=="stack_operand" for op,a in code.values()),
                              digest])
        for name in sorted(set.union(*(set(v) for v in details.values()))):
            vals=[c[name] for c in details.values()]
            rows.append([layout,name,*vals,vals[-1]-vals[0],vals[-1]-vals[-2]])
    save(out/"bm8.tsv",["layout","class","w1","q3","z3","b4","b4-w1","b4-z3"],rows)
    save(out/"sizes.tsv",["layout","arm","mode","instructions","last_offset","stack","sha256"],sizes)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
