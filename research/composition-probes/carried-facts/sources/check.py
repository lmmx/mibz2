"""Coverage of the pre-screen. Run in the repository. No timing."""

import csv
from collections import Counter
import hashlib
from pathlib import Path
import subprocess

base = "9ebec124a36cfb0286d43742515f06863ea182af"
lines = subprocess.check_output(["git", "show", f"{base}:frontier/dead-ends.tsv"])
assert hashlib.sha256(lines).hexdigest() == (
    "73eb4d0b899074b9295cb23b0c746d7347fa7fafa7d0e72f8682e983b8087a12"
)
records = list(csv.DictReader(lines.decode().splitlines(), delimiter="\t"))
seen = []
with Path(__file__).with_name("stops.tsv").open() as f:
    for row in csv.DictReader(f, delimiter="\t"):
        assert all(row.values())
        for item in row["lines"].split(","):
            ends = item.split("-")
            seen.extend(range(int(ends[0]), int(ends[-1]) + 1))
assert sorted(seen) == list(range(2, 2 + len(records)))
print(len(records), "distinct rows", Counter(row["verdict"] for row in records))

# Match the retrospective source index to the actual opportunities.
# Require a proposal with no known matching operation for every group.
directory = Path(__file__).parent
with (directory.parent / "extension/results/ranking.tsv").open() as f:
    fresh = {row["id"] for row in csv.DictReader(f, delimiter="\t") if row["history"] == "New"}
audit = (directory / "stops.tsv").read_text().splitlines()
mapping = (
    (directory / "precedents.md").read_text().split("## From each obstruction to a new pairing")
)
assert len(mapping) == 2
rows = [x.split("|") for x in mapping[1].splitlines() if x.startswith("| ")][1:]
assert all(len(x) == 5 and x[3].strip() for x in rows)
assert [int(x[1]) for x in rows] == list(range(2, len(audit) + 1))
assert len(fresh) == 17 and fresh == {x[2].strip() for x in rows}
print(len(rows), "obstruction groups mapped to", len(fresh), "distinct pairings")
