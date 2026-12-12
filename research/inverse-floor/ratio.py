import csv
import sys
from statistics import median
cells = {}
for row in csv.DictReader(open(sys.argv[1]), delimiter="\t"):
    k = int(row["workers"]), int(row["mode"])
    cells.setdefault(k, {})[int(row["round"])] = (float(row['ms']), float(row['wait_ms']))
print("workers mode wall min max wait vs_dense vs_supplied")
for (w, m), rows in sorted(cells.items()):
    assert set(rows) == set(range(1, 8))
    t = [v for v,_ in rows.values()]
    ratios = [median(v/cells[w,j][i][0] for i,(v,_) in rows.items()) for j in (0,1)]
    print(w,m,*[round(v,4) for v in (median(t),min(t),max(t),median(q for _,q in rows.values()),*ratios)])
