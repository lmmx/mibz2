"""Account once for the issued instructions of both local builders and their common loop."""
from collections import Counter
import csv
from pathlib import Path
import sys

import p4,p17,z3_audit
from profile import save,sha


def main(work,arm,out):
    assert arm in ("l14","l17","l2","f01","f03","x72","c71","h81","k84","v91","v92")
    builder="::position_nodes" if arm in ("f01","f03","x72","c71","h81","k84","v91","v92") else "::local_nodes"
    ref="h81" if arm in ("v91","v92") else "x72" if arm in ("h81","k84") else "f03" if arm in ("x72","c71") else "q3"
    z3_audit.audit(work,out,arm,builder)
    tab,classes=[],[]
    for l in "DJ":
        for fn,key in (("nodes","nodes"),("bm8","eliminate")):
            rows={}
            for a in (ref,arm):
                if fn=="nodes":
                    p4.HOT[fn]="::rank_nodes_from_edges" if a=="q3" else builder
                with (p4.BASE/a.upper()/"arcs.tsv").open() as f:
                    amt,=[int(r["Ir"]) for r in csv.DictReader(f,delimiter="\t")
                          if r["layout"]==l and r["arc"]==key]
                rows[a],_,_=p4.classify(work,l,a,fn,amt)
                for mode in ("sim","worker") if fn=="bm8" else ("sim",):
                    data=p4.asm(work/f"{a}-{mode}-{l}.asm",p4.HOT[fn])
                    tab.append([l,a,mode,fn,len(data),max(data)-min(data),
                                sum(p4.category(*t)=="stack_operand" for t in data.values()),
                                sha("".join(p17.relative_text(data)).encode())])
            delta=Counter()
            for cat in sorted(set.union(*(set(r) for r in rows.values()))):
                old,new=rows[ref][cat],rows[arm][cat]
                classes.append([l,fn,cat,old,new,new-old])
                delta[cat]=new-old
            print(l,fn,"net Ir",sum(delta.values()),"explicit stack",delta["stack_operand"],
                  "children",delta["child"])
    save(out/"sizes.tsv","layout arm mode fn instructions offset stack normalized_sha256".split(),tab)
    save(out/"classes.tsv",f"layout fn class {ref} candidate delta".split(),classes)


if __name__=="__main__":
    work,arm,out=sys.argv[1:]
    main(Path(work),arm,Path(out))
