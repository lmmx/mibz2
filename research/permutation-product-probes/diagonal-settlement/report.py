"""Check the count replay and compute the frozen diagnostic and break-even rates."""
from collections import Counter
import csv
import json
from pathlib import Path
from statistics import median

here = Path(__file__).resolve().parent
cost = here.parents[1] / "cost-map" / "results"
prices = json.loads((cost / "i9-prices.json").read_text())


def read(name):
    with (here / name).open() as src:
        return [Counter({k: int(v) for k, v in row.items() if v})
                for row in csv.DictReader(src, delimiter=" ")]


counts = read("counts.txt")
rows = read("times.txt")
assert len(counts) == len(rows) == 431
for i, (ref, row) in enumerate(zip(counts, rows)):
    assert row["block"] == i and all(row[k] == v for k, v in ref.items())
    assert not row["open"] or row["iso"]

admitted = [r for r in rows if r["open"]]
other = [r for r in rows if not r["open"]]
assert len(admitted) == 233
p = prices["atlas_primitives"]
for key in ("n", "m", "strips", "out_bytes", "rle1_runs"):
    src = {"out_bytes": "out", "rle1_runs": "starts"}.get(key, key)
    assert sum(r[src] for r in admitted) == prices["counts_x1"][key]

for name, group in (("first", admitted[:117]), ("held", admitted[117:]),
                    ("all Open", admitted), ("non-Open (no change)", other)):
    total = Counter()
    for r in group:
        total.update(r)
    print(name, len(group), {k: total[k] for k in counts[0] if k not in ("block", "open")})
    if not total["open"]:
        continue
    # Live entries only. Excludes allocations, capacity, ABI padding
    # outside events, vector headers and oracle's full rows.
    def payload(r):
        return 12*r["strips"] + 4*r["pages"] + 8*r["starts"]
    gross = total["out"] * p["settle_l1_byte"]["ns_10t"]
    diff = gross - total["out"] * p["crc_unfused_byte"]["ns_10t"]
    print(f"payload B {sum(map(payload, group))} max/block {max(map(payload, group))}")
    print(f"gross {gross/1e6:.6f} ms  minus CRC scenario {diff/1e6:.6f} ms")
    print(f"break-even per probe alone {diff/total['probes']:.4f} ns, "
          f"per strip alone {diff/total['strips']:.4f} ns")
    ratios = []
    for k in range(7):
        a, b = total[f"acq{k}"], total[f"scan{k}"]
        ratios.append(a/b)
        print(f"{k} acquisition ms {a/1e6:.6f} scan ms {b/1e6:.6f} ratio {a/b:.4f}")
    print(f"paired median {median(ratios):.4f}")
    if name == "held":
        print("STOP" if median(ratios) >= 1 else "integration analysis only")
