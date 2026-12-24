"""Verify cut/tape identities and charge both lookup routes."""
import csv
from collections import Counter,defaultdict
from pathlib import Path
from statistics import median
import sys

def report(name,mode):
    def rows(path):
        with Path("data",path+".tsv").open() as f:
            for row in csv.DictReader(f,delimiter="\t"):
                yield {k:int(v) for k,v in row.items()}
    oracle={(x["id"],x["t"]):x for x in rows("b-"+name)}
    durations=defaultdict(Counter)
    seen=set()
    for x in rows(f"g-{mode}-{name}"):
        key=x["id"],x["t"]
        assert (*key,x["round"]) not in seen
        seen.add((*key,x["round"]))
        ref=oracle[key]
        assert ref["labelled"]==x["entries"]
        assert ref["labelled"]+(x["t"]-1)*ref["seeds"]==x["tape"]
        durations[x["t"],x["round"],"all" if x["id"]>=24 else "subset"].update(x)
    assert all((i,t,0) in seen for i,t in oracle if t in (8,32))
    for t in (8,32):
        a=durations[t,0,"all"]+durations[t,0,"subset"]
        out=[a["tape"]/a["n"]]
        out.extend(a[s]/a["n"] for s in ("base_ns","build_ns","rank_ns","post_ns","direct_ns","output_ns"))
        print(name,mode,t,*(f"{x:.5f}" for x in out),end="")
        if name=="train":
            rounds=[durations[t,i,"subset"] for i in range(10)]
            assert all(v["n"]==rounds[0]["n"]>0 for v in rounds)
            print(" subset median direct/rank",round(median((v["direct_ns"]+v["post_ns"])/v["rank_ns"] for v in rounds),4))
        else:print()

print("split mode T tape/n base build rank post direct output")
for x in sys.argv[1:]:
    report(x,"normal")
    if x=="train":report(x,"pop")
