from tolls import read
a=read("bare");b=read("saving")
assert len(a)==4*len(b)==4*431
for j in range(4):
    v=a[j::4]
    for x,y in zip(v,b):
        for k in "i n initial".split():assert x[k]==y[k]
        assert x["k"]<=y["k"] and bool(x["old"])==bool(y["cycles"])
    print("power",v[0]["pow"],"mode",v[0]["obs"])
    print([(k,sum(x[k] for x in v)) for k in "k groups old ties arcs blocked invalid".split()],"depth",max(x["depth"] for x in v))
    print("problem",[(x["i"],x["blocked"],x["invalid"]) for x in v if x["blocked"] or x["invalid"]])
print("removed",sum(y["k"]-x["k"] for x,y in zip(a[::4],b)))
