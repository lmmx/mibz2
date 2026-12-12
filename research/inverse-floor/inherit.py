from tolls import read
from collections import Counter
s=read("inherit")
a=read("frontiers")
b=read("rootservice")
assert len(s)==1293 and len(a)==len(b)==431
t=[Counter() for _ in range(3)]
for r in s:
    i=r["i"];q=r["rule"]
    if not q:
        for k in "n k depth colour mask bydepth bycolour bymask".split():assert r[k]==a[i][k],(k,i,r[k],a[i][k])
        for k in "n k heads lines m1 m2 work".split():assert r[k]==b[i][k],(k,i,r[k],b[i][k])
    else:assert r["k"]==s[3*i+1]["k"]
    t[q].update(r)
for k in t[0]:
    print(k,*(a[k] for a in t))
print("body bytes",*(a["lines"]*64 for a in t))
print("ms",*(round(a["work"]*4/49050000,7) for a in t))
