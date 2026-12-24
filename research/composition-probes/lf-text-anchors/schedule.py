import csv
from collections import Counter
from pathlib import Path
import sys

def rows(path):
    with Path("data",path+".tsv").open() as f:
        for a in csv.DictReader(f,delimiter="\t"):
            yield {k:int(v) for k,v in a.items()}

def oracle(name):
    e={x["id"]:x for x in rows("j-seed-"+name)}
    assert len(e)=={"train":117,"held":116,"distinct":256}[name]
    count=0
    for x in rows("i-"+name):
        if x['cap']==8 and x["b"]==0:
            y=e[x["id"]];count+=1
            assert (x["k4"],x["q4"],x["n"])==(y["entries"],y["queries"],y["n"])
    assert count==len(e)
    s=Counter()
    for v in e.values(): s.update(v)
    n=s["n"]
    cost=(s["entries"]*1.624+s["forward"]*1.33+s["queries"]*4.45)/n+0.10
    print(name,"entries/n seeds/n loops forward/n queries/n screening_ns/B")
    print(*(f"{s[k]/n:.6f}" for k in ("entries","seeds")),s["loops"],
          *(f"{s[k]/n:.6f}" for k in ("forward","queries")),f"{cost:.6f}")
    return e

def check(name,e):
    s=Counter();peak=0
    for row in rows("j-"+name):
        ref=e.pop(row["id"])
        assert all(row[k]==v for k,v in ref.items())
        assert row["entries"]+row["forward"]-row["seeds"]==row["tape"]
        peak=max(row["build_bytes"],peak);s.update(row)
    assert not e
    print("tape/n peak_B base build query emit settle total")
    ns=[s[k+"_ns"] for k in ("base","build","query","emit","settle")]
    print(f"{s['tape']/s['n']:.6f}",peak,*(f"{v/s['n']:.5f}" for v in [*ns,sum(ns)]))

if __name__=="__main__":
    for split in sys.argv[1:]:
        ref=oracle(split)
        if Path("data","j-"+split+".tsv").exists(): check(split,ref)
