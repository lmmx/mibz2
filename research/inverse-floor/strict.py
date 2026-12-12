import csv
from collections import Counter

with open("strict.tsv") as f:
    sums={h:Counter() for h in (0,16)}
    seen=set()
    for d in csv.DictReader(f,delimiter="\t"):
        h=int(d.pop("h"));b=int(d.pop("block"));g=sums[h]
        assert (b,h) not in seen
        seen.add((b,h))
        for k,x in d.items():
            g[k]=max(g[k],int(x)) if k in ("peak","longest","span") else g[k]+int(x)
assert seen=={(b,h) for b in range(431) for h in sums}
print("item h0 h16")
for k in sums[0]:
    print(k,sums[0][k],sums[16][k])
for h,d in sums.items():
    print(h,"delayed strict",d["strict"]-d["imm_strict"],"immediate equal",d["equal"]-d["delayed"])
