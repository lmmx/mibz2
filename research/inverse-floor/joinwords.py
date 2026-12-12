from collections import Counter,defaultdict
from tolls import read
s=read("joinwords")
r=read("suffixes")
d=read("confluent")
assert len(s)==len(d)==2155
t=defaultdict(Counter)
for x,y in zip(s,d):
    for k in "i n a pool h".split():assert x[k]==y[k]
    assert x["raw"]==y["lit"]
    assert x["entries"]==y["tokens"]
    z=r[x["i"]]
    assert x["full"]==z["dictionary"] and x["words"]==z["words"]
    if x["h"]==1:
        assert x["repeated"]==0 and x["alive"]==x["words"]-x["entries"]==z["mixed"]-y["mixed"]
    t[x["h"]].update(x)
print("threshold",*t)
for k in "entries pool raw repeated extra fan alive max words full skip init claim link join".split():
    if k in ("fan","max"):print("max_"+k,*(max(x[k] for x in s if x["h"]==h) for h in t))
    else:print(k,*(v[k] for v in t.values()))
print("combined_ns",*(v["init"]+v["claim"]+v["link"]+v["join"] for v in t.values()))
q=t[1]
print("wire_bytes",q["full"]+4*q["words"]+4*q["a"]+36*431)
