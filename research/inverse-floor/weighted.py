import csv
d=list(csv.DictReader(open("weighted.tsv"),delimiter="\t"))
assert len(d)==431
print("metric sum max nonzero")
for k in d[0]:
    a=[int(r[k]) for r in d]
    print(k,sum(a),max(a),sum(x!=0 for x in a))
q=next(r for r in csv.DictReader(open("priority.tsv"),delimiter="\t") if r["rule"]=="N" and int(r["percent"])==50)
for a,b in (("long","spans"),("rawlong","mass"),("known","links"),("pieces","parts")):
    assert sum(int(r[a]) for r in d)==int(q[b])
