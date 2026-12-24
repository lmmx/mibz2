"""Audit sample counts and sparse final placement."""
import csv
from collections import Counter
from pathlib import Path
import sys

def read(file):
    with Path("data",file+".tsv").open() as f:
        for row in csv.DictReader(f,delimiter="\t"):
            yield {k:int(v) for k,v in row.items()}

def summarize(name):
    ref={r["id"]:r for r in read("b-"+name) if r["t"]==32}
    totals=Counter();peak=0
    for r in read("k-"+name):
        b=ref.pop(r["id"])
        assert r["entries"]==b["labelled"]
        assert all(r[k]==b[k] for k in ["n","m","queries","bytes"])
        assert r["dense"]==int(r["quartets"]*128>r["n"])
        totals.update(r);peak=max(peak,r["plan_bytes"])
    assert not ref
    s=totals
    print(name,"n bytes queries quartets edits dense fraction_flagged peak_plan_B")
    print(*(s[k] for k in ("n","bytes","queries","quartets","edits","dense")),f"{s['flags']/s['queries']:.7f}",peak)
    print("base build query join write crc total (VM diagnostics)")
    ns=[s[k+"_ns"] for k in ("base","build","query","join","write","crc")]
    print(*(f"{v/s['n']:.5f}" for v in [*ns,sum(ns)]))
if __name__=="__main__":
    for s in sys.argv[1:]: summarize(s)
