from difference import gather
x=gather("rendezvous","h packed","index bits capacity")
ref=gather("difference","h shift","indexed capacity")
assert len(x)==10
print("h packed",*x[(1,0)])
for k,d in sorted(x.items()):
    h,packed=k
    for v in ("n","narrow","visits","proper","active"):
        assert d[v]==ref[h,0][v]
    assert d["groups"]==ref[h,0]["entrances"]
    assert d["groups"]+d["frags"]==ref[h,0]["frag"]
    assert d["whole"]+d["partial"]==d["active"]
    print(*k,*d.values())
print("edges over 32 bits")
import csv
with open("rendezvous.tsv") as f:
    for d in csv.DictReader(f,delimiter="\t"):
        if int(d["bits"])>32 and d["packed"]=="0":
            print(d["block"],d["h"],d["bits"])
