from tolls import read
from collections import Counter,defaultdict
s=read("membrane");d=read("avoidance")
assert len(s)==431*2*8
a=defaultdict(Counter)
for x in s:
    h,p=x["h"],x["p"]
    v=d[10*x["i"]+5+h.bit_length()-1]
    assert x["start"]==v["initial"] and x["splits"]==v["cuts"]
    assert x["live"]>=v["strong"] and x["dual"]==x["removed"]+p*x["cuts"]<=x["start"]-v["strong"]
    a[h,p].update(x)
print("h price total covered splits moved cost deepest rounds_total")
for (h,p),x in a.items():
    print(h,p,*(x[k] for k in ("start","live","cuts","removed","dual")),max(y["deep"] for y in s if (y["h"],y["p"])==(h,p)),x["waves"])
for h in (1,8):
    print("fix",h,"bound on required splits given fraction in thousandths of original eligible mass")
    for t in (999,990,975,950,900,800,700,500):
        val,p=max((0,0),max(((x["dual"]-x["start"]*(1000-t)//1000+p-1)//p,p) for (hh,p),x in a.items() if hh==h))
        feasible=min(x["cuts"] for (hh,p),x in a.items() if hh==h and x["live"]*1000>=x["start"]*t)
        print(t,p,val,feasible)
