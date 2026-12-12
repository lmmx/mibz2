from tolls import read
from collections import Counter,defaultdict
s=read("avoidance");d=read("aperture")
assert len(s)==4310
a=defaultdict(Counter);b=defaultdict(Counter)
for x in s:
    j=x["i"]*5+x["h"].bit_length()-1
    assert x["initial"]==d[j]["occ"]
    m=(x["split"],x["h"])
    a[m].update(x)
    if x["legalstrong"]:b[m].update(x)
print("grant h cuts initial first weak strong mixed splits weak_splits whole legal_weak legal_strong mass_if_legal")
for k,x in a.items():
    print(*k,*(x[j] for j in "extra initial first weak strong mixed cuts weakcuts whole legalweak legalstrong".split()),b[k]["strong"])
