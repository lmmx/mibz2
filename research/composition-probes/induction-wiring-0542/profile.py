"""Summarize the release stage map, including branch sites in the two requested stages."""
from collections import Counter, defaultdict
from pathlib import Path
import subprocess
import sys

tree, exe, cg = map(lambda x: Path(x).resolve(), sys.argv[1:])
sys.path.insert(0, str(tree / "research/cost-map/recalibration"))
import attribute

binary = attribute.Binary(exe, tree)
events, own, _ = attribute.callgrind(cg, binary)
asm = {}
for line in subprocess.check_output(["objdump", "-d", "-Mintel", "--no-show-raw-insn", str(exe)], text=True).splitlines():
    if "\t" in line and ":" in line:
        a, op = line.split(":", 1)
        asm[int(a,16)] = op.strip().split(" <")[0]
tot = defaultdict(Counter)
print("group", *events, sep="\t")
for a, cost in own.items():
    stage, f, fn = binary.stage_of[a]
    if stage in ("induction", "wiring"):
        c = Counter(dict(zip(events,cost)))
        tot[stage].update(c)
        tot[stage + "/" + fn].update(c)
for k,c in sorted(tot.items()):
    print(k, *(c[x] for x in events), sep="\t")
print("address", "stage", "function", "instruction", *events, sep="\t")
for a, cost in sorted(own.items()):
    stage, f, fn = binary.stage_of[a]
    if stage in ("induction", "wiring") and cost[0] >= 10000:
        print(hex(a),stage,fn,asm.get(a, "?"),*cost,sep="\t")
