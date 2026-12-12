import csv
from collections import Counter,defaultdict
def read(ext):
    return [{k:int(v) for k,v in r.items()} for r in csv.DictReader(open("powers."+ext),delimiter="\t")]
a=read('log');b=read('tsv')
assert len(a)==431 and len(b)==431*140
vals=[r for r in a if r["groups"]]
print("with live groups",len(vals))
for k in ["m","groups","visits","zero","moment","conflict","cycles","first_clear","first_acyclic","maxvalue"]:
    print(k,sum(x[k] for x in vals),max(x[k] for x in vals))
print("max shifted total pairs",sum(x["moment"]//2-x["zero"] for x in vals))
for k in ["first_clear","first_acyclic"]:
    print(k,sorted(Counter(r[k] for r in vals).items()))
bad=defaultdict(list)
for r in b:
    bad[r["k"],r["direction"]].append(r)
print("k comparisons edges unresolved +/− max_depth #pairs_blocks #cyclic_blocks")
for k,s in bad:
    if s:continue
    z=bad[k,s]
    price=[sum(t[k] for t in z) for k in ["pairs","edges","unresolved"]]
    print(k,*price,sum(t["unresolved"] for t in bad[k,1]),max(t["levels"] for t in z),
          sum(bool(t["pairs"]) for t in z),sum(bool(t["unresolved"]) for t in z))
print("k=2 cycles",[(r['i'],r['unresolved']) for r in bad[2,0] if r['unresolved']])
