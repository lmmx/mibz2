"""Compute net CPU-ms with and without excess-size cancellations."""
from collections import Counter
import csv
from pathlib import Path

P = Path(__file__).resolve().parent
for policy in ("bounded", "free_space"):
    passed = True
    for cell, nblocks, joins, cold in [("wiki",233,1647746,169337),("h06",136,1094007,71533)]:
        with (P/"evidence"/f"E6-{cell}-slab.txt").open() as f:
            rows = [{k:int(v) for k,v in row.items()} for row in csv.DictReader(f,delimiter=" ")]
        assert (len(rows),sum(r["joins"] for r in rows),sum(r["cold"] for r in rows)) == (nblocks,joins,cold)
        active = [r for r in rows if policy=="free_space" or r["top"]<=r["limit"]]
        c = Counter()
        for row in active:
            c.update(row)
        gifts = c["hot_ok"] + c["cold_ok"]
        print(policy, cell, f'blocks={len(active)}/{len(rows)} peak_request={max(r["top"] for r in rows)}',
              f'hot={c["hot_ok"]/(joins-cold):.4%} cold={c["cold_ok"]/cold:.4%}',
              f'logical={c["logical"]} traffic={c["moved"]}')
        for rate in (25,75):
            net = (c["moved"]/(rate*1e6)+(gifts-1.25*c["joins"])/5.05e6)*(4 if cell=="wiki" else 1)
            print(f"GB/s={rate} CPU_ms_net={net:.4f} sensitivity_wall_ms={net*.079:.4f} to {net*.1:.4f}")
            if rate==25:
                passed &= (net>=13.2 and c["cold_ok"]/cold>=.5) if cell=="wiki" else net>0
    print("gate" if policy=="bounded" else "counterfactual", passed)
