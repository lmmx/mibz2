from tolls import read
from collections import Counter
s=read("suffixes")
assert len(s)==431
t=Counter()
for r in s:t.update(r)
print("key sum maximum")
for k in "n runs a depth classes active pieces joins words derived dictionary unique literals mixed".split():
    print(k,t[k],max(x[k] for x in s))
print("peel expanded raw translations exits seeds roots residual changes")
for q in (0,1,2,4,8,16):
    print(q,*(t[k+str(q)] for k in "expanded raw translations exits seeds roots residual changes".split()))
