from pathlib import Path
from collections import Counter
import csv

P = Path(__file__).resolve().parent
passed = True
for cell, blocks, joins, cold in [("wiki",233,1647746,169337),("h06",136,1094007,71533)]:
    with (P/"evidence"/f"E7-{cell}.txt").open() as f:
        rows = [{k:int(v) for k,v in row.items()} for row in csv.DictReader(f, delimiter=" ")]
    c = Counter()
    for r in rows:
        c.update(r)
    assert (len(rows),c["joins"],c["cold"]) == (blocks,joins,cold)
    print(cell,*[f"{k}={v}" for k,v in c.items()])
    hot_hits, cold_hits = c["hit_hot"], c["hit_cold"]
    print(f"hot={hot_hits/(joins-cold):.4%} cold={cold_hits/cold:.4%}")
    copies = 4 if cell=="wiki" else 1
    issue = copies*(8*hot_hits+40*cold_hits-2*joins)/5.05e6
    print(f"issue_CPU_ms={issue:.4f}")
    for rate in (25,75):
        net = copies*(c["bytes"]/(rate*1e6)+(2*(hot_hits+cold_hits)-2*joins)/5.05e6)
        print(f"GB/s={rate} traffic_CPU_ms={net:.4f} sensitivity_wall_ms={net*.079:.4f} to {net*.10:.4f}")
        if rate==25:
            passed &= (net>=13.2 and issue>=10.4) if cell=="wiki" else (net>0 and issue>0)
print("gate",passed)
