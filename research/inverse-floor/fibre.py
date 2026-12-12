from collections import Counter,defaultdict
from tolls import read
s=read("fibre");b=read("suffixes")
assert len(s)==431*6
tab=defaultdict(Counter)
for x in s:
    i=x["i"];t=x["tail"],x["style"]
    if t==(0,0):
        for k,j in zip("a words stored unique depth".split(),"a words dictionary literals depth".split()):assert x[k]==b[i][j],(i,k)
    tab[t].update(x)
print("tail,style",*tab)
for k in "n a fallback one equal pending inside words stored unique depth calls cut".split():
    print(k,*(v[k] for v in tab.values()))
for k in "depth a words".split():
    print("max_"+k,*(max(x[k] for x in s if (x["tail"],x["style"])==j) for j in tab))
print("fallback_blocks",*(sum(x["fallback"]>0 for x in s if (x["tail"],x["style"])==j) for j in tab))
print("volume",*(x["a"]*4+4*x["words"]+x["stored"]+36*431 for x in tab.values()))
