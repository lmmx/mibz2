"""Frozen clocks and the relaxed bound on the direct cut-and-seed algorithm."""
from collections import Counter,defaultdict
from pathlib import Path
import csv,sys

def rows(filename):
    with Path("data",filename+".tsv").open() as f:
        for a in csv.DictReader(f,delimiter="\t"):
            yield {k:int(v) for k,v in a.items()}

def load(name):
    known={(a["id"],a["t"]):a for a in rows(name)}
    values=defaultdict(Counter)
    seen=set()
    for a in rows("l-"+name):
        key=(a["cap"],a["rule"],a["budget"])
        ident=(a["id"],*key)
        assert ident not in seen
        seen.add(ident)
        s=known[a["id"],a["cap"]]
        assert a["n"]==s["n"] and a["r"]==known[a["id"],1]["labelled"]
        assert a["any_fast"]<=a["fast"] and a["any_serial"]<=a["serial"]
        if a["rule"]==0:
            # A supplies the primary start and omits a last advance. L reads every token.
            assert (a["entries"],a["queries"])==(s["labelled"],s["queries"]+1)
            assert a["reg_fast"]<=a["fast"] and a["reg_serial"]<=a["serial"]
        values[key].update(a)
    assert len(seen)==len(values)*{"train":117,"held":116,"distinct":256}[name]
    assert len({row["n"] for row in values.values()})==1
    if name=="train": assert len(values)==85
    else: assert set(values)==options(load("train"))
    return values

def pick(data,metric="fast",fixed=False):
    return min((k for k in data if not fixed or k[1]==0),key=lambda k:(data[k][metric],*k))

def options(data):
    return {k for k in data if k[1]==0}|{pick(data),pick(data,"serial")}

if __name__=="__main__":
    train=load("train")
    if sys.argv[1:]==["--freeze"]:
        for k in sorted(options(train)): print(*k)
        sys.exit(0)
    for name in sys.argv[1:]:
        data=train if name=="train" else load(name)
        print(name,"H rule budget K/n forward/n probes/n queries/n fast serial relaxed_fast relaxed_serial regular_fast regular_serial")
        for k in sorted(options(train)):
            b=data[k]
            vals=[b["entries"],b["forward"],b["entries"]+b["forward"],b["queries"]]
            vals.extend(b[s]/1000 for s in ("fast","serial","any_fast","any_serial","reg_fast","reg_serial"))
            print(*k,*(f"{v/b['n']:.6f}" for v in vals))
        print("trained fast",pick(train),"fixed fast",pick(train,fixed=True),"trained serial",pick(train,"serial"))
