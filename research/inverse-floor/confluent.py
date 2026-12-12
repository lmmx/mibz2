from collections import defaultdict,Counter
from tolls import read
s=read("confluent");d=read("aperture")
assert len(s)==len(d)==5*431
t=defaultdict(Counter)
for x,y in zip(s,d):
    for k,j in zip("i h n a occ steps levels entries lit stopped".split(),"i h n a occ work level edges s paths".split()):
        assert x[k]==y[j]
    assert x["stopped"]+x["completed"]==x["a"]
    assert x["bytes"]==4*(x["lit"]+x["a"]+x["tokens"]+1)+8+x["pool"]
    assert x["exception"]<=x["a"]*(x["a"].bit_length()-1)
    assert x["levels"]==x["branch"]+x["unary"]
    assert x["mixed"]<=1
    t[x["h"]].update(x)
print("threshold",*t)
for j in x:
    if j in ["i","h"]:continue
    if j in ["peak","depth","reserved"]:
        print("max_"+j,*(max(q[j] for q in s if q["h"]==h) for h in t))
    else:print(j,*(v[j] for v in t.values()))
print("constructor ns",*(e["claim"]+e["init"]+e["link"] for e in t.values()))
