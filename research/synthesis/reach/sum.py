from collections import Counter, defaultdict
import csv
from pathlib import Path

dat = defaultdict(Counter)
for r in csv.DictReader(Path("trial.csv").open()):
    row = {k: int(v) for k, v in r.items()}
    a = dat[row["k"]]
    a.update(row)
    a["cnt"] += 1
    a["ok"] += row["bad"] == 0
    a["no"] += row["infinite"] > 0
cols = "k cnt ok no grams heads cuts bank marks bad witnesses lower add bytes material"
print(cols)
for k, a in sorted(dat.items()):
    a.update({"lower": a["witnesses"]*(k+1), "material": a["bank"]+a["bytes"]})
    a["k"] = k
    print(*(a[t] for t in cols.split()))
