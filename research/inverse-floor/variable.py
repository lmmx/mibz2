from collections import Counter
from tolls import read
import csv
def source(path):return [{k:int(v) for k,v in row.items()} for row in csv.DictReader(open(path),delimiter="\t")]
t=read("variable");a=read("variable_all");p=source("powers.log")
assert len(t)==233*128 and len(a)==233*2
for x in a[::2]:
    y=p[x["i"]]
    assert x["conflict"]==y["conflict"] and x["total"]==y["moment"]//2-y["zero"]
    assert x["cycles"]<=y["cycles"] and x["first"]<=y["first_acyclic"]
for mode in (0,1):
    z=a[mode::2]
    print("mode",mode,"nonzero",sum(x["k"]-1 for x in z))
    for key in "conflict cycles invalid total peak first depth stuck".split():
        print(key,sum(x[key] for x in z),max(x[key] for x in z))
    print("first",sorted(Counter(x["first"] for x in z).items()))
ref={(x["i"],x["mode"],x["power"]):x for x in read("domains") if x["level"]==0}
po={(x["i"],x["k"]):x for x in source("powers.tsv") if not x["direction"]}
print("power mode ties arcs blocked depth invalid blocks_blocked")
for k in range(1,65):
    for m in range(2):
        z=t[64*m+k-1::128];assert len(z)==233
        for x in z:
            assert x["mode"]==m and x["power"]==k
            y=po[x["i"],k]
            if m==0:
                assert x["ties"]==y["pairs"]
            if not x["invalid"] and x["blocked"]:assert y["unresolved"]
            if k<=2:
                y=ref[x["i"],m,k]
                assert x["blocked"]==y["unresolved"]
                if not x["blocked"]:assert x["depth"]==y["rounds"]
        print(k,m,sum(x["ties"] for x in z),sum(x["arcs"] for x in z),sum(x["blocked"] for x in z),
              max(x["depth"] for x in z),sum(x["invalid"] for x in z),sum(x["blocked"]>0 for x in z))
c={}
for line in open("variable.log"):
    i,m,p,*v=map(int,line.split())
    c.setdefault((m,p),[]).append(v)
for key,r in sorted(c.items()):
    print(key,[sum(v[min(j,len(v)-1)] for v in r) for j in range(max(map(len,r)))])
