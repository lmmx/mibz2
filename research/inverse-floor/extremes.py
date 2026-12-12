from tolls import read
from collections import Counter
v=read("extremes")
assert len(v)==4*431
for p in range(1,5):
    group=v[p-1::4];t=Counter()
    for x in group:
        t.update(x);assert x["p"]==p
    print(p,"removed",t["low"],t["low"]+t["more"],"fractions",round(t["low"]/t["start"],7),round((t["low"]+t["more"])/t["start"],7),"splits",t["cuts"],t["few"],"max SCC",max(x["peak"] for x in group),"tight",t["small"],t["components"])
