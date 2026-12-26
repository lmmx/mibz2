"""Z3. Disjoint branch locations in the paid observations."""
from collections import Counter
import csv
from pathlib import Path
import sys

from p4 import asm, failure
from p6 import S, observe
import p6
from profile import save
from score import EVENTS


def audit(work, out, arm="z3", builder="::provisional_nodes"):
    with (out/"parts.tsv").open() as f:
        costs = {v["layout"]:v for v in csv.DictReader(f,delimiter="\t") if v["stage"]=="nodes"}
    p6.FN = builder
    rows, totals = [], []
    for l in "DJ":
        stem = f"{arm}-sim-{l}"
        machine = asm(work/(stem+".asm"), p6.FN)
        sites, summary = {},Counter()
        for pc,arc,v in observe(work/(stem+"-wiki-217.cg")):
            summary.update(v)
            if not arc:
                sites.setdefault(pc,Counter()).update(v)
        assert all(summary[k]==int(costs[l][k]) for k in EVENTS)
        guards = cmov = count = misses = 0
        for pc,v in sorted(sites.items()):
            op,args = machine[pc]
            if op.startswith("cmov"):
                cmov += v["Ir"]
            if op.startswith("j") and op!="jmp":
                guard = failure(machine,pc)
                dest = args.split()[0]
                guards += int(guard)*v["Ir"]
                count += v["Bc"]
                misses += v["Bcm"]
                rows.append([l,hex(pc),op,dest,int(guard),v["Ir"],v["Bc"],v["Bcm"]])
                if not guard and v["Bc"]>S*.01:
                    print(l,hex(pc),op,dest,v["Bc"],v["Bcm"])
        totals.append([l,guards,f"{guards/S:.5f}",cmov,count,misses,
                       summary["Bc"]-count,summary["Bcm"]-misses])
        print(l,guards/S,"guards per S",cmov/S,"cmov per S")
    save(out/"branches.tsv",["layout","pc","op","dest","guard","Ir","Bc","Bcm"],rows)
    save(out/"guards.tsv",["layout","guard","guard_per_S","cmov","Bc","Bcm",
                           "child_Bc","child_Bcm"],totals)


if __name__=="__main__":
    audit(*map(Path,sys.argv[1:]))
