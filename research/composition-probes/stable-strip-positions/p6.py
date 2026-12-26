"""P6. Within the exact P0 binaries count the two loop bodies separately."""
from collections import Counter
import csv
from pathlib import Path
import sys

from p4 import asm, category, failure
from profile import save
from score import ratios, EVENTS

HERE = Path(__file__).resolve().parent
FN = "::rank_nodes_from_edges"
# Absolute PCs of first strip, L exit, first pair, F exit,
# no final G path, no final I path, two gap branches, start-map region.
LIMITS = {
    "D": (0x87fe0, 0x8823b, 0x88310, 0x883fa, 0x8847d, 0x88562,
          0x880c3, 0x8832b, 0x88018, 0x880c0),
    "J": (0x8b1f0, 0x8b46a, 0x8b540, 0x8b63e, 0x8b6ca, 0x8b7b4,
          0x8b2e3, 0x8b563, 0x8b232, 0x8b2e0),
}
S = 375526


def observe(path):
    here = arc = False
    for line in path.read_text().splitlines():
        if line.startswith("events: "):
            assert line.split()[1:] == EVENTS
        if line.startswith("fn="):
            here = line.endswith(FN)
        elif here and line.startswith("calls="):
            arc = True
        elif here and line.startswith("0x"):
            row = line.split()
            v = list(map(int, row[2:]))
            v.extend([0]*(len(EVENTS)-len(v)))
            yield int(row[0], 16), arc, Counter(dict(zip(EVENTS,v)))
            arc = False
    assert not arc


def main(work, out):
    with (HERE/"results/P0/parts.tsv").open() as f:
        ref = {r["layout"]:Counter({k:int(r[k]) for k in EVENTS})
               for r in csv.DictReader(f,delimiter="\t") if r["stage"]=="nodes"}
    out.mkdir(parents=True, exist_ok=True)
    rows, sites = [], []
    for layout in "DJ":
        stem = "stock-sim-"+layout
        code = asm(work/(stem+".asm"),FN)
        l, x, f, y, nog, noi, g, i, s, t = LIMITS[layout]
        for first, last in ((l,x),(f,y)):
            jump = max(addr for addr in code if addr < last)
            assert code[jump][0].startswith("j") and int(code[jump][1].split()[0],16)==first
        phases = {k:Counter() for k in ("prefix","domain","G_tail","image","closure","calls")}
        detail = {k:Counter() for k in ("G","I","before")}
        total = Counter()
        sampled = {}
        for pc, arc, values in observe(work/(stem+"-wiki-217.cg")):
            # Same address can appear once per incoming block.
            sampled.setdefault((pc,arc), Counter()).update(values)
        for (pc,arc), v in sorted(sampled.items()):
            total.update(v)
            phase = ("calls" if arc else "prefix" if pc<l else "domain" if pc<x
                     else "G_tail" if pc<f or nog<=pc<noi else "image" if pc<y else "closure")
            if not arc:
                op,args = code[pc]
                if category(op, args) == "stack_operand":
                    v.update(stack=v["Ir"])
                if op.startswith("j") and op!="jmp":
                    guard = failure(code, pc)
                    sites.append([layout,phase,hex(pc),op, args.split()[0],int(guard),
                                  v["Ir"],v["Bc"],v["Bcm"]])
                    if guard:
                        v.update(guard=v["Ir"])
                if pc==g or pc==i:
                    assert v["Bc"]==S
                    detail["G" if pc==g else "I"].update(v)
                if s<=pc<t:
                    detail["before"].update(v)
            phases[phase].update(v)
        assert total == ref[layout], (layout,total,ref[layout])
        assert all(total[k] == sum(p[k] for p in phases.values()) for k in EVENTS)
        for label, group in [("phase",phases), ("within",detail)]:
            for key, values in group.items():
                a, b, *_ = ratios(total,values)
                rows.append([layout,label,key]+[values[k] for k in EVENTS]
                            + [values["stack"],values["guard"],f"{b:.2f}",f"{b/a:.6f}"])
                print(layout, key, f"{b/a:.3%}",values["Bcm"],"misses",
                      f'{values["stack"]/S:.2f} stack', f'{values["guard"]/S:.2f} guards')
    save(out/"parts.tsv",["layout","type","region"]+EVENTS+
         ["stack","guards","U","fraction"],rows)
    save(out/"branches.tsv",["layout","region","address","op","dest",
                             "guard","Ir","Bc","Bcm"],sites)


if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
