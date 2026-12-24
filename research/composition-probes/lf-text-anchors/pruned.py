"""Verify the sparse constructor against the dense oracle on each block."""
import csv
import sys
from collections import Counter, defaultdict
from pathlib import Path

def rows(filename):
    with Path("data",filename+".tsv").open() as f:
        for row in csv.DictReader(f,delimiter="\t"):
            yield {k:int(v) for k,v in row.items()}

def compare(name):
    key=lambda a:(a["id"],a["cap"],a["w"])
    ref={key(a):a for a in rows("e-"+name) if not a["back"] and a["extra"]}
    data=defaultdict(Counter)
    peak=Counter()
    seen=set()
    for a in rows("h-"+name):
        b=ref[key(a)]
        assert key(a) not in seen
        seen.add(key(a))
        assert all(a[k]==b[k] for k in ("n","m","entries","queries")), (a,b)
        assert a["tape"]==a["entries"]+a["forward"]-a["seeds"]
        t=a["cap"]
        data[t].update(a)
        data[t]["children"]+=b["children"]
        peak[t]=max(peak[t],a["build_bytes"])
    assert len(seen)==3*{"train":117,"held":116,"distinct":256}[name]
    print("name cap entries tape seeds forward setup_probes children queries peak_B base build query emit settle total")
    for t,a in sorted(data.items()):
        n=a["n"]
        counts=[a[k] for k in ("entries","tape","seeds","forward")]+[a["entries"]+a["forward"],a["children"],a["queries"]]
        ns=[a[k+"_ns"] for k in ("base","build","query","emit","settle")]
        print(name,t,*(f"{x/n:.6f}" for x in counts),peak[t],*(f"{x/n:.4f}" for x in [*ns,sum(ns)]))

if __name__=="__main__":
    for name in sys.argv[1:]:
        compare(name)
