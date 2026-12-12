import csv
from collections import Counter

with open("descent.tsv") as f:
    sums={h:Counter() for h in (0,4,8,16,32)}
    seen=set()
    for d in csv.DictReader(f,delimiter="\t"):
        h=int(d.pop("h"));b=int(d.pop("block"));g=sums[h]
        assert (b,h) not in seen
        seen.add((b,h))
        for k,x in d.items():
            g[k]=max(g[k],int(x)) if k in ("max_class","fan","links","chain","longest","capacity") else g[k]+int(x)
assert seen=={(b,h) for b in range(431) for h in sums}
print("item",*sums)
for k in sums[0]:
    print(k,*(d[k] for d in sums.values()))
for h,d in sums.items():
    assert d["probe"]==d["strict"]+d["equal"]+d["wider"]
    assert d["H"]+d["stored"]-d["unit"]<=d["volume"]
    print(h,"plain/stored",round(d["full"]/d["stored"],3),"slack",d["volume"]-d["H"]-d["stored"]+d["unit"])
