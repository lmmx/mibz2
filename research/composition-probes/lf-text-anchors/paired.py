"""Summarize complete pairs, excluding round zero (warm-up)."""
import csv
import itertools
from pathlib import Path
from statistics import median

def interval(xs):
    # Distribution-free 97.85% sign interval for ten independent pairs.
    # On the shared runner use this only to describe dispersion.
    assert len(xs)==10
    s=sorted(xs)
    return s[1],s[-2]

def report(path):
    with path.open() as f:
        rows=list(csv.DictReader(f,delimiter="\t"))
    assert len(rows)==22
    assert all(row["direct"]=="true" and row["bytes"]=="838800784" for row in rows)
    base=[];candidate=[];ratios=[]
    for r,(_,g) in enumerate(itertools.groupby(rows,key=lambda x:int(x["round"]))):
        pair=list(g)
        assert len(pair)==2 and int(pair[0]["round"])==r
        assert (pair[0]["mode"]=="0")==bool(r%2)
        c,t=sorted(pair,key=lambda row:int(row["mode"]))
        assert int(c["mode"])==0 and int(t["mode"])>0 and int(t["hits"])>0
        if r:
            base.append(int(c["wall_ns"])/1e6)
            candidate.append(int(t["wall_ns"])/1e6)
            ratios.append(candidate[-1]/base[-1])
    a,b=interval(ratios)
    print(path.name,f"{median(base):.2f} {median(candidate):.2f} {median(ratios):.4f} [{a:.4f}, {b:.4f}] {sum(x<1 for x in ratios)}/10")

for path in sorted(Path("data").glob("direct-*.tsv")):
    if len(path.read_text().splitlines())==23:
        report(path)
