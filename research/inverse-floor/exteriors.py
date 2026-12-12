import csv
from skips import sums

cols = "n runs self selfmass cyc wrap last events changed regular tight units lost marks_ns query_ns"
if __name__ == "__main__":
    x = sums("exteriors", "min", cols)
    print("m", cols, "penalty")
    for (m,), a in sorted(x.items()):
        print(m, *(a[k] for k in cols.split()), a["regular"] - a["tight"])
    with open("heredity.tsv") as f:
        before = {(r["block"], r["min"]): r["emitted"] for r in csv.DictReader(f, delimiter="\t") if r["ext"]=="0"}
    with open("exteriors.tsv") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            assert r["regular"] == before.pop((r["block"], r["min"]))
    assert not before
