from tolls import read
from collections import Counter
a=read("pair");b=read("reorder");c=read("signature")
assert len(a)==len(b)==len(c)==431
s=Counter()
for x,y,z in zip(a,b,c):
    for k in ["i","n","k","active","decoded"]:assert x[k]==y[k]
    assert x["unknown"]==z["unknown"] and x["edges"]==z["arcs"] and x["space"]==z["size"]
    assert x["retries"]==x["flips"]==int(not z["solutions"])
    s.update(x)
print("sum x1 peak")
for k in s: print(k,s[k],max(x[k] for x in a))
print("canonical orbits",sorted(Counter(x['rounds'] for x in a).items()),"exhausted",[(x["i"],x["trials"]) for x in a if x["trials"]])
print("logical bytes with starts and count",sum(16+((x["n"]+15)//16)*64 for x in a))
from pathlib import Path
size=sum(24+((x["n"]+15)//16)*64 for x in a)
assert Path("../../target/floor/pair.bin").stat().st_size==size
print("file incl. i,CRC",size)
