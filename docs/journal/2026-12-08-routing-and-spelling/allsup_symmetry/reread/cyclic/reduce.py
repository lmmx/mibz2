from pathlib import Path
import sys, csv

home = Path(__file__).resolve().parent
ref = {int(r["block"]): r for r in csv.DictReader(Path(sys.argv[1]).open()) if r["k"] == "4"}
profiles = {}
for path in sys.argv[2:]:
    for r in csv.DictReader(Path(path).open()):
        row = {k: int(v) for k, v in r.items()}
        arm, block = row["arm"], row["block"]
        assert row["total"] == sum(row[k] for k in ("edge", "word", "storage"))
        assert int(ref[block]["m"]) == row["m"]
        if not arm:
            for k in ("edge", "total"):
                assert int(ref[block][k]) == row[k]
            assert int(ref[block]["dict"]) == row["word"]
        profiles.setdefault(arm, {})[block] = row
keys = "m slots bands moved edge word storage total".split()
print("arm," + ",".join(keys) + ",benefit,better,same,worse")
for arm in sorted(profiles):
    rec = profiles[arm]
    assert rec.keys() == ref.keys()
    benefit = [int(ref[k]["total"]) - r["total"] for k, r in rec.items()]
    print(
        arm,
        *(sum(r[k] for r in rec.values()) for k in keys),
        sum(benefit),
        sum(d > 0 for d in benefit),
        benefit.count(0),
        sum(d < 0 for d in benefit),
        sep=",",
    )
