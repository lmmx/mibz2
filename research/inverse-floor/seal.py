from collections import Counter
from tolls import read
s=read("seal");v=read("intervalcount")
assert len(s)==431
c=Counter()
for a,d in zip(s,v):
    assert a["count"]==d["events"]
    assert a["first"]+a["end"]-a["second"]==a["count"]
    assert a["first"]==d["prefix"] and a["end"]==d["end"]
    c.update(a)
for k in s[0]:print(k,c[k],max(a[k] for a in s))
print("combined_ns",sum(c[k] for k in ("init","cert","order","resid","finish")))
