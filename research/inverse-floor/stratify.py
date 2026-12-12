from skips import sums

fields="pages small N1 N2 N3 act pool bytes store build_ns"
data=sums("stratify","mode A B C D",fields)
assert len(data)==60
print("mode A B C D",fields,"pass")
for k,d in sorted(data.items()):
    assert d["bytes"]==4*d["act"]+8*d["pages"]+d["pool"]
    assert d["store"]==sum(d[t]*w for t,w in zip(("small","N1","N2","N3"),k[1:]))
    ok=d["bytes"]<=60000000 and d["act"]<=6000000 and d["store"]<=9022856*32
    print(*k,*(d[x] for x in fields.split()),int(ok))
