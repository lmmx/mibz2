from tolls import read
from collections import Counter,defaultdict
s=read("aperture");d=read("suffixes")
assert len(s)==431*5
sums=defaultdict(Counter)
for x in s:
    h=x["h"];z=d[x["i"]]
    for left,right in zip("occ level work s paths".split(),"raw expanded translations residual roots".split()):
        assert x[left]==z[right+str(h)]
    sums[h].update(x)
print("per h total ×1")
for k in x:
    if k in ("hash","i"):continue
    if k=="h":print("threshold",*sums.keys());continue
    print(k,*(a[k] for a in sums.values()))
for k in ("peak","long"):
    print(k,"max",*(max(x[k] for x in s if x["h"]==q) for q in sums))
print("work + remaining runs",*(a["work"]+a["rs"] for a in sums.values()))
