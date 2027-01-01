"""Replay E8 score without looking at block inputs or elapsed time."""
from pathlib import Path
from collections import Counter
import csv
P = Path(__file__).resolve().parent
passed = True
for cell, blocks, steps, joins, cold in [("wiki",233,2286440,1647746,169337),("h06",136,1773737,1094007,71533)]:
    with (P/"evidence"/f"E8-{cell}.txt").open() as f:
        rows = [{k:int(v) for k,v in row.items()} for row in csv.DictReader(f, delimiter=" ")]
    s = Counter()
    for r in rows:
        for prefix in ("", "new_"):
            assert r[prefix+"price"] == 23*r[prefix+"steps"]+7*r[prefix+"joins"]+40*r[prefix+"cold"]
        assert r["price"]>=r["new_price"] and r["cuts"]>r["failed"]+r["better"]
        assert r["min_steps"]<=r["new_steps"]
        s.update(r)
    assert (len(rows),s["steps"],s["joins"],s["cold"]) == (blocks,steps,joins,cold)
    print(cell,*[f"{k}={v}" for k,v in s.items()])
    change = 1-s["new_price"]/s["price"]
    print(f'improved_blocks={sum(r["better"]>0 for r in rows)} price_drop={change:.5%}',
          f'max_step_drop={1-s["min_steps"]/s["steps"]:.5%}')
    if cell=="wiki":
        print(f'favourable_x4_CPU_ms={118.11*change:.4f} cycle_x4_CPU_ms={4*(s["price"]-s["new_price"])/5.05e6:.4f}')
    passed &= change>=(.112 if cell=="wiki" else .05)
print("gate",passed)
