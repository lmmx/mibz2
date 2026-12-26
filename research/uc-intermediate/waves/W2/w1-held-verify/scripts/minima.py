"""Per-block minima of the SPI constructor ratios (the W1 out/minima-x1-train.txt quantities) on a split, from the
inventor scripts' outputs; r per block from the independent census.
usage: python3 minima.py LABEL SPI_PREFIX FWD_PREFIX INDEP.jsonl  -> out/minima-LABEL.txt"""
import json
import os
import sys

lab, sp, fp, ind = sys.argv[1:5]
R = {d["id"]: d["r"] for d in map(json.loads, open(ind))}
lines = []
for t in ("comma", "colon", "commacolon", "quote", "punct"):
    f = f"{sp}-{t}.jsonl"
    if not os.path.exists(f):
        continue
    L = [json.loads(l) for l in open(f)]
    a = min((d["cells"] / R[d["id"]], d["id"]) for d in L)
    b = min(((d["cells"] - d["cells_jumped"]) / R[d["id"]], d["id"]) for d in L)
    lines.append(f"  constructor {t:10s} blocks {len(L)}  min origin-tracked cells/r {a[0]:.3f} (id {a[1]})  "
                 f"min non-jumped/r {b[0]:.3f} (id {b[1]})")
for t in ("comma", "colon", "commacolon"):
    f = f"{fp}-{t}.jsonl"
    if not os.path.exists(f):
        continue
    L = [json.loads(l) for l in open(f)]
    a = min((d["fwd_events"] / R[d["id"]], d["id"]) for d in L)
    b = min(((d["fwd_events"] - d["fwd_jumped"]) / R[d["id"]], d["id"]) for d in L)
    lines.append(f"  forward     {t:10s} blocks {len(L)}  min events/r {a[0]:.3f} (id {a[1]})  "
                 f"min non-jumped/r {b[0]:.3f} (id {b[1]})")
txt = f"[{lab}]\n" + "\n".join(lines)
print(txt)
open(f"out/minima-{lab}.txt", "w").write(txt + "\n")
