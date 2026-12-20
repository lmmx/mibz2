"""Reduce raw records without pooling identity between blocks."""

import csv
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path

here = Path(__file__).resolve().parent
root = Path(sys.argv[1])
with (here.parents[1] / "cost-map/results/block-costs.tsv").open() as f:
    ids = {int(r["block"]) for r in csv.DictReader(f, delimiter="\t") if r["is_open"] == "1"}
assert len(ids) == 233
groups = defaultdict(dict)
for filename in ("bands", "leaps", "nested"):
    with (root / filename).open() as f:
        for line in f:
            if not line.startswith("TRACE "):
                continue
            _, block, arm, kind, joins, payload = line.split(maxsplit=5)
            n, size, units, gaps = map(json.loads, payload.replace("] [", "]|[").split("|"))
            assert len(gaps) == n[0] and n[3] <= n[1] and size[3] <= size[1]
            group = groups[arm, kind]
            assert int(block) not in group
            group[int(block)] = (n + size + units + [int(joins)], Counter(gaps))

assert len(groups) == 66
rows = {}
with (here / "counts.tsv").open("w") as f:
    print(
        "arm scope n a b c shared a_B b_B c_B shared_B units_a units_b units_c units_shared issues max_n gap1 le4 le8 le16 le64 p50 p95 p99 max".replace(
            " ", "\t"
        ),
        file=f,
    )
    for key, group in sorted(groups.items()):
        assert set(group) == ids
        values, gaps = zip(*group.values())
        totals = list(map(sum, zip(*values)))
        hist = Counter()
        for g in gaps:
            hist.update(g)
        assert 0 not in hist
        n = sum(totals[:3])
        rows[key] = (n, totals, hist)
        cumulative = [sum(v for k, v in hist.items() if k <= d) for d in (1, 4, 8, 16, 64)]
        pct = []
        for p in (50, 95, 99, 100):
            s = 0
            for k, v in sorted(hist.items()):
                s += v
                if 100 * s >= p * totals[0]:
                    pct.append(k)
                    break
            else:
                pct.append(0)
        print(
            *key, n, *totals, max(sum(x[:3]) for x in values), *cumulative, *pct, sep="\t", file=f
        )

for a in ("D1", "P17", "P33", "P65", "H17", "H33", "H65", "N1", "N2"):
    # Identity and bytes must agree. DAG leaf work varies by arm.
    n, t, h = rows[a, "all"]
    m, v, g = rows["flat", "all"]
    assert (n, t[:8], h) == (m, v[:8], g)
    assert t[-1] == v[-1] and n == 106866
for arm, leaves in [("N1", 411224), ("N2", 761473), ("L13", 327998)]:
    assert sum(rows[arm, "deferred"][1][8:11]) == leaves
for k in ("17", "33", "65"):
    assert rows["P" + k, "deferred"] == rows["H" + k, "deferred"]
for arm, m2, distinct in [
    ("quote", 2687898, 731505),
    ("top1", 2689041, 733161),
    ("top4", 6813783, 1785615),
    ("top16", 18888024, 745693),
]:
    n, t, _ = rows[arm, "all"]
    assert (n, t[2], sum(t[4:7]), t[-1]) == (m2, distinct, 2 * 26567581, 26567581)
    assert sum(rows[arm + "-bytes", "all"][1][4:7]) == 209697662
