"""Show paired screen medians. Ticks include system time."""

import json
import statistics
import sys
from collections import defaultdict

group = defaultdict(list)
for p in sys.argv[1:]:
    for r in map(json.loads, open(p)):
        group[r["name"], r["arm"]].append(r)
print(
    "name arm n wall_ms ticks faults rss_KiB tape_B eager_B prefix_B construct_us plan_ms drop_ms"
)
for (name, arm), rows in group.items():

    def m(k, d=1):
        """Compute the cell median in the requested units."""
        return round(statistics.median(r[k] / d for r in rows), 2)

    print(
        name,
        arm,
        len(rows),
        m("ns", 1e6),
        m("ticks"),
        m("faults"),
        m("peak"),
        m("tape"),
        m("eager"),
        m("prefix"),
        m("construct", 1000),
        m("plan_ns", 1e6),
        m("free", 1e6),
    )
