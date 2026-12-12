from tolls import read
s=read("intervalcount");b=read("countsets")
assert len(s)==431
for x,y in zip(s,b):
    assert x["events"]==y["cyc"]
    assert x["prefix"]==y["start"] and x["end"]==y["end"]
    assert x["start"]-x["prefix"]==y["holes"]
    if not x["ok"]:print("miss",x)
for k in ("events","live","hist","search","ok"):
    print(k,sum(x[k] for x in s),max(x[k] for x in s))
