import csv
from collections import defaultdict
rows=defaultdict(dict)
for d in csv.DictReader(open("priority.tsv"),delimiter="\t"):
    name=d.pop("rule")
    fraction=int(d.pop("percent"))
    rows[name][fraction]={k:int(v) for k,v in d.items()}
a=rows["forward"][100]
assert all(r[100]==a for r in rows.values())
print("100 percent",a)
for what in ("mass","links","bits","lines","regions","inside_chain","spans","parts","prefix"):
    cat=("fraction" if what in ("mass","links","bits","lines") else "total")
    print(what,cat,"at per-block 10,25,50,75,90 percent")
    for name,r in rows.items():
        vals=[r[p][what] for p in (10,25,50,75,90)]
        if cat=="fraction":vals=["%.6f"%(v/a[what]) for v in vals]
        print("%8s"%name,*vals)
