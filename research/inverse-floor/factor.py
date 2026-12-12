from collections import Counter
from tolls import read
import csv
a=read("factor")
b=[{k:int(v) for k,v in r.items()} for r in csv.DictReader(open("factor.log"),delimiter="\t")]
assert len(a)==sum(r["lines"] for r in b)==38518
assert len(b)==431
def freq(s,a):return dict(sorted(Counter(r[s] for r in a).items()))
for s in ["k","t","risk"]:print(s,freq(s,a))
for s in ["groups","arcs","unsolved"]:print(s,sum(r[s] for r in b))
for cost in ["need","comb"]:
    for perm in ["tied","full"]:
        z=[r for r in a if r[cost]>r["bits"]+r[perm]]
        print(cost,perm,"uncovered",len(z),"visits",sum(r["k"] for r in z),"size",freq("k",z),"t",freq("t",z),"prefix",freq("p",z))
print("risk in fitting",sum(r["risk"] and r['comb']<=r['bits']+r['full'] for r in a))
