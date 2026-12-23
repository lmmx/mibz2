"""Reproduce the conditional crossover, in ns per original retained row."""
import csv
import runpy
from pathlib import Path

here = Path(__file__).resolve().parent
overlap = runpy.run_path(str(here.parents[1] / "cost-map/plan.py"))["apply_composition_overlap"]
base = 99.13
gain = 1.39 + 0.52
gather = 0.097 / 0.1979
with (here / "rows.tsv").open() as f:
    data = list(csv.DictReader(f, delimiter="\t"))
assert len(data) == 4 * 233
whole = sum(int(r["m"]) for r in data if r["depth"] == "2")
assert whole == 26567581
scale = 0.104 * 4 * whole / 1e6
needed = 0.03 * base / (scale * 0.8359)
print(f"gate {needed:.6f} ns per original retained row")
print("set depth rows merges chains gathers bands tests mixed entries gross budget gather split book clear net projected_ms free_split_ms")
for name, count in [("train", 117), ("held", 116), ("all", 233)]:
    for d in range(2, 6):
        group = [r for r in data if int(r["depth"]) == d and name in (r["split"], "all")]
        assert len({r["id"] for r in group}) == count
        sizes = {int(r["book"]) for r in group}
        assert len(sizes) == 1
        size = sizes.pop()
        n, e, chain, q, bands, tests, mixed = (
            sum(int(r[field]) for r in group)
            for field in "m merges chains gathers bands tests mixed".split()
        )
        assert all(int(r["visits"]) + int(r["merges"]) == int(r["m"]) for r in group)
        gross = gain * e / n
        charge = gather * q / n
        split = (1.024 * tests + 8.65 * mixed) / n
        book = size * 17 * count * 2 * 0.006 / n
        clear = 4 * 0.006
        net = gross - charge - split - book - clear
        projected = overlap(base, base - scale * net)[0]
        free_split = overlap(base, base - scale * (gross - charge))[0]
        print(name, d, n, e, chain, q, bands, tests, mixed, size,
              *(f"{v:.6f}" for v in (gross, gross - needed, charge, split, book, clear,
                                       net, projected, free_split)))
