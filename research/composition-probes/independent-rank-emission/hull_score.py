"""E9 coverage in the existing production partition, no inferred time ratio."""
import csv
from pathlib import Path
from collections import Counter
P = Path(__file__).resolve().parent
passed = True
for name, blocks, m in [("wiki",232,26368392),("h06",136,27896313)]:
    with (P/"evidence"/f"E9-{name}.txt").open() as f:
        rows = [{k:int(v) for k,v in row.items()} for row in csv.DictReader(f,delimiter=" ")]
    s = Counter()
    for r in rows:
        assert r["m"]>=r["pair"]>=r["hull"]>=r["either"]>=r["wide"]+r["single"]
        assert r["either"]>=max(r["source"],r["suffix"]) and r["either"]<=r["source"]+r["suffix"]
        s.update(r)
    assert (len(rows), s["m"])==(blocks,m)
    coverage = s["either"]/m
    wide = s["wide"]/s["either"]
    print(name,*[f"{k}={v}" for k,v in s.items()])
    print(f'free_pair={s["pair"]/m:.4%} one_translation={coverage:.4%} wide_share={wide:.4%}')
    if name=="wiki":
        gross = coverage*306.30
        print(f'gross_CPU_ms={gross:.4f} net12_CPU_ms={gross-12*4*s["bands"]/5.05e6:.4f}',
              f'net24_CPU_ms={gross-24*4*s["bands"]/5.05e6:.4f}')
    passed &= coverage>=(.063 if name=="wiki" else .04) and wide>=.5
print("gate",passed)
