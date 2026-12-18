"""Reproduce the untimed census totals from immutable per-block observations."""
import collections
import csv
from pathlib import Path

root = Path(__file__).parent
totals = collections.defaultdict(collections.Counter)
for filename in ["synthetic.tsv", "corpora.tsv"]:
    with (root / "data" / filename).open() as source:
        for row in csv.DictReader(source, delimiter="\t"):
            family = row.pop("family")
            values = {key: int(value) for key, value in row.items()}
            assert values["certified"] + values["changed"] == values["unequal"]
            assert values["alias_ts"] + values["alias_bs"] + values["alias_fresh"] == values["changed"]
            assert values["changed_prev"] == values["changed"]
            totals[family]["cases"] += values["case"] if filename == "synthetic.tsv" else 1
            for key, value in values.items():
                if key not in {"case", "rows"}:
                    totals[family][key] += value

print("family\tcases\tequal\tunequal\tcertified\tchanged\tcertified_of_unequal\tcertified_of_all")
for family, counts in totals.items():
    unequal, equal, certified = counts["unequal"], counts["equal"], counts["certified"]
    print(f"{family}\t{counts['cases']}\t{equal}\t{unequal}\t{certified}\t{counts['changed']}\t"
          f"{certified / unequal:.10f}\t{certified / (unequal + equal):.10f}")
