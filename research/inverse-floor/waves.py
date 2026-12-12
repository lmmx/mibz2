from tolls import read
from collections import Counter,defaultdict
s=read("waves")
b=read("rootservice")
assert len(s)==12*431 and len(b)==431
t=defaultdict(Counter)
for x in s:
    i,m,d=x["i"],x["mode"],x["data"]
    assert x["k"]==b[i]["k"]
    if m==0 and d:
        for k in "heads lines m1 m2 work".split():assert x[k]==b[i][k]
    t[m,d].update(x)
print("mode with_data visits descriptors lines bytes misses1 misses2 service_ms")
for p,x in t.items():print(*p,x["k"],x["heads"],x["lines"],64*x["lines"],x["m1"],x["m2"],round(x["work"]*4/49050000,7))
