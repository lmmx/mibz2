from collections import Counter
from tolls import read
a=read("waveset");b=read("bare")
assert len(a)==862 and len(b)==1724
for p in (1,2):
    s=Counter()
    for x,y in zip(a[p-1::2],b[2*p-1::4]):
        for k in ["n","i","k","groups"]:assert x[k]==y[k]
        assert x["power"]==p and not (y["blocked"] or y["invalid"])
        for j in range(y["depth"]+1,8):assert x["c"+str(j)]==0
        s.update(x)
    print("power",p)
    for k in s:
        if k not in ("power","i"):print(k,s[k])
