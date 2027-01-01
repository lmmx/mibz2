from pathlib import Path
import csv
from collections import Counter

rows = list(csv.DictReader((Path(__file__).parent/"evidence"/"E2.txt").open(),delimiter=" "))
counts = Counter()
for row in rows:
    counts.update({k:int(v) for k,v in row.items()})
m = counts["m"]
assert len(rows)==232 and m==26368392 and counts["bands"]==612870
for key in list(rows[0])[3:]:
    x=counts[key]
    print(f"{key:>10s}  {x:10d}  {x/m:8.3%}",end=" ")
    if key.startswith(("prior","any")):
        print(f"{306.30*x/m:5.2f} CPU-ms {0.1*306.30*x/m:4.2f} ideal-ms")
    else:
        print("per visit")
print("gate",counts["prior4"]/m>=0.10 and counts["prior8"]/m>=0.05)
