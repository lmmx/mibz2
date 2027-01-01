"""Summarize only attributable, complete within-layout pairs of /proc samples."""
import json
from pathlib import Path
import statistics as st

import sys

home = Path(__file__).parent / (sys.argv[1] if len(sys.argv)>1 else "vm")
raw = [json.loads(x) for x in (home/"paired.jsonl").read_text().splitlines()]
seen = {}
for line in (home/"observed.jsonl").read_text().splitlines():
    entry = json.loads(line)
    i = entry["row"]
    row = raw[i]
    cmd = entry["cmd"]
    assert Path(cmd[0]).parts[1] == row["role"]+"-"+row["layout"]
    assert int(cmd[3]) == row["t"] and Path(cmd[4]).stem == row["name"]
    assert i not in seen
    seen[i] = entry["kb"] / 1024
print(len(seen), "observed of",len(raw), "start row",min(seen),"(0-based)")
print("name T pairs median_stock median_cand max_stock max_cand (MiB)")
for name in dict.fromkeys(x["name"] for x in raw):
    for t in (4,2):
        cells = {"stock":[], "cand":[]}
        for i in range(next(i for i,x in enumerate(raw) if x["r"]>=0),len(raw),2):
            if raw[i]["name"] != name or raw[i]["t"] != t or i not in seen or i+1 not in seen:
                continue
            for j in (i,i+1):
                cells[raw[j]["role"]].append(seen[j])
        a, b = cells.values()
        assert len(a) == len(b)
        if a:
            print(name,t,len(a),*(round(op(z),2) for op in (st.median,max) for z in (a,b)))
