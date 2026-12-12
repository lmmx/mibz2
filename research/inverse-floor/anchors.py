from skips import sums
import csv

cols="n runs split pieces look extra fresh leaves defs copies shortB long longB root alarms marks positive portions propagated counts setup_ns write_ns finish_ns"
x=sums("anchors","mode",cols)
with open("firstwrite.tsv") as f:
    base={r["block"]:r for r in csv.DictReader(f,delimiter="\t") if (r["h"],r["leaf"])==("0","1")}
with open("anchors.tsv") as f:
    for r in csv.DictReader(f,delimiter="\t"):
        if r["mode"]=="0":
            c=base.pop(r["block"])
            for k in ("n","look","leaves","defs","copies","longB","pieces","shortB","extra"):
                assert c[k]==r[k]
            assert int(c["symbols"])+1==int(r["fresh"])
assert not base
print("item base carry fence")
for c in cols.split():
    print(c,*(x[(m,)][c] for m in range(3)))
for m in (1,2):
    print(m,"relative fresh, copies, long delta",
          *(x[(m,)][c]/x[(0,)][c] for c in ("fresh","copies")),x[(m,)]["long"]-x[(0,)]["long"])
