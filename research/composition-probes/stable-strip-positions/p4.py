"""Explain the frozen E7 failure by dynamic instruction classes on the same runs."""
from collections import Counter
import csv
from pathlib import Path
import re
import sys
from profile import save

BASE = Path(__file__).resolve().parent/"results"
HOT = dict(bm8=">::eliminate_narrow_bm8_avx2", slots="::slots::eliminate_arrivals")


def asm(path,fn):
    groups = re.split(r"\n(?=[0-9a-f]{16} <)",path.read_text())
    group, = [g for g in groups if g.partition("\n")[0].endswith(fn+">:")]
    out = {}
    for line in group.splitlines()[1:]:
        m=re.match(r"\s*([0-9a-f]+):\s+(\S+)\s*(.*)$",line)
        if m:
            out[int(m.group(1),16)] = (m.group(2),m.group(3))
    return out


def executed(path,fn):
    here = arc = False
    count, child = Counter(),0
    for line in path.read_text().splitlines():
        if line.startswith("fn="):
            here = line.endswith(fn)
        elif here and line.startswith("calls="):
            arc=True
        elif here and line.startswith("0x"):
            row=line.split()
            v=int(row[2])
            if arc:
                child+=v
                arc=False
            else:
                count[int(row[0],16)] += v
    assert not arc
    return count,child


def failure(code,at):
    # Branch straight to a panic/failed assertion block with no further decision.
    points=list(code)
    target=int(code[at][1].split()[0],16)
    for _ in range(20):
        if target not in code:
            return False
        op, operands=code[target]
        if op.startswith("call"):
            return "panic" in operands or "fail" in operands
        if op == "jmp":
            target=int(operands.split()[0],16)
            continue
        if op.startswith("j") or op in ("ret", "ud2"):
            return False
        off=points.index(target)+1
        if off>=len(points):
            return False
        target=points[off]
    return False


def category(op,args):
    if "%rsp" in args and "(" in args:
        return "stack_operand"
    if re.search(r"%[xyz]mm",args):
        return "vector"
    if op.startswith("mov") and "(" in args:
        return "move_memory"
    if op.startswith("mov"):
        return "move_register"
    if op.startswith("j") and op!="jmp":
        return "conditional"
    if op.startswith(("cmp","test")):
        return "compare"
    if op.startswith(("sh","or","and","xor","sar","bzhi","bt","ror","rol")):
        return "bits"
    if op.startswith(("lea","add","sub","inc","dec","imul","neg")):
        return "arithmetic"
    if op.startswith("nop") or (op=="xchg" and args.strip()=="%ax,%ax"):
        return "padding"
    return "other"


def classify(work,layout,arm,kind,total):
    name = f"{arm}-sim-{layout}"
    code=asm(work/(name+".asm"),HOT[kind])
    count,child=executed(work/(name+"-wiki-217.cg"), HOT[kind])
    cases, ops, checks = Counter(), Counter(), []
    for pc,v in count.items():
        op,args = code[pc]
        k=category(op,args)
        cases[k]+=v
        ops[(k,op)]+=v
        if k=="conditional" and failure(code,pc):
            checks.append([layout,arm,kind,hex(pc),op,args.partition(" ")[0],v])
    cases["child"]=child
    assert sum(cases.values())==total,(name,kind,sum(cases.values()),total)
    return cases, [[layout,arm,kind,k,op,v] for (k,op),v in sorted(ops.items())],checks


def main(work,out):
    with (BASE/"P1.tsv").open() as src:
        steps=sum(int(r["steps"]) for r in csv.DictReader(src,delimiter="\t")
                  if r["block"] not in ("total","79","97"))
    ops,checks,counts,table=[],[],{},[]
    for layout in "DJ":
        for arm,folder in (("stock","P0"),("e7","E7")):
            with (BASE/folder/"arcs.tsv").open() as f:
                raw = {r["arc"]:int(r["Ir"]) for r in csv.DictReader(f,delimiter="\t")
                       if r["layout"]==layout}
            for kind,key in (("bm8","eliminate"), ("slots","contact")):
                if arm=="stock" and kind=="slots":
                    continue
                a,o,c=classify(work,layout,arm,kind,raw[key])
                counts[layout,arm,kind]=a
                ops+=o
                checks+=c
        stock=counts[layout,"stock","bm8"]
        old=counts[layout,"e7","bm8"]
        new=counts[layout,"e7","slots"]
        diff={k:new[k]+old[k]-stock[k] for k in set(stock)|set(old)|set(new)}
        for k in sorted(diff):
            table.append([layout,k,stock[k],old[k],new[k],diff[k],f"{diff[k]/steps:.6f}"])
        allowance = new["stack_operand"]+max(0,diff["vector"])+max(0,diff["child"])
        print(layout,steps,"affected contacts", "total excess",sum(diff.values()),
              "allowance",allowance,"residual",sum(diff.values())-allowance)
        print("per affected contact", {k:round(v/steps,3) for k,v in sorted(diff.items())})
        print("branches to failure",sum(row[-1] for row in checks
                                        if row[0]==layout and row[2]=="slots"))
    save(out/"instructions.tsv",
         ["layout","class","bm8_all","bm8_fallback","e7","extra","extra_per_contact"],table)
    save(out/"opcodes.tsv",["layout","arm","routine","class","opcode","Ir"],ops)
    save(out/"checks.tsv",["layout","arm","routine","from","jump","to","dynamic_Ir"],checks)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
