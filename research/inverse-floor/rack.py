from collections import Counter,defaultdict
from tolls import read
v=read("rack")
baseline={(x["rule"],x["i"]):x for x in read("shelf") if x["form"]==2 and x["width"]==16}
assert len(v)==431*36
totals=defaultdict(Counter);peak=Counter()
for x in v:
    r,o,w=[x[k] for k in ("rule","how","cap")];ref=baseline[r,x["i"]]
    for k in ("n","k","classes"):assert x[k]==ref[k]
    assert x["lower"]==ref["headers"]
    if o==1 and w==1:
        for k in ("headers","active","m1","m2","work"):
            assert ref[k]==x[{"headers":"heads","active":"lines"}.get(k,k)]
    assert x["work"]==4*x["k"]+8*x["m1"]+24*x["m2"]
    assert x["lines"]*16==x["k"]+x["heads"]+x["padding"]
    key=r,o,w
    totals[key].update(x)
    peak[key]=max(peak[key],x["lines"]*16)
print("rule how cap heads minheads lines floor totalB peak_slots unfilledB one joint m1 m2 ms")
for key in sorted(totals):
    x=totals[key];assert x["n"]==209706557
    print(*key,x["heads"],x["lower"],x["lines"],x["floor"],x["lines"]*64,peak[key],x["padding"]*4,x["one"],x["joint"],x["m1"],x["m2"],round(x["work"]*4/49050000,6))
