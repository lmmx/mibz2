"""Read audit.csv on stdin. The corpus denominator is the sum of raw L-run counts."""

import csv, sys

rows = [{k: int(v) for k, v in d.items()} for d in csv.DictReader(sys.stdin)]
a, b = [[r for r in rows if r["sep"] == s] for s in (58, 44)]
assert len(a) == len(b) == 233 and all(
    x["block"] == y["block"] == i and x["runs"] == y["runs"] for i, (x, y) in enumerate(zip(a, b))
)
r = sum(x["runs"] for x in a)
assert r == 15141602
print("arm,events,runs,events_per_run,blocks_at_least_one_per_run")


def report(name, values):
    print(
        f"{name},{sum(values)},{r},{sum(values) / r:.6f},{sum(v >= d['runs'] for v, d in zip(values, a))}"
    )


for lim in (8, 16, 0):
    report("Open" + str(lim), [x["steps" + str(lim)] + x.get("visits" + str(lim), 0) for x in a])
for name, group in [("colon", a), ("comma", b)]:
    for metric in ("lower_by_subtraction", "lower_counted"):
        report(name + "_" + metric, [x[metric] for x in group])
    report(
        name + "_with_terminal_starts", [x["reader_links"] + x["translated_starts"] for x in group]
    )
report(
    "best_of_two_lower_counted", [min(x["lower_counted"], y["lower_counted"]) for x, y in zip(a, b)]
)
