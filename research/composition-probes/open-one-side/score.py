"""Aggregate integer counts with no post-selection on the second split."""
import csv
import sys
from collections import defaultdict
from pathlib import Path

source, freeze, out = map(Path, sys.argv[1:])
groups = defaultdict(list)
with source.open() as f:
    for row in csv.DictReader(f):
        groups[int(row["id"])].append({k: int(v) for k, v in row.items()})
blocks = list(groups.values())
assert len(blocks) >= 25
rules = [("n%d-t%d-s%d" % (r["N"], r["T"], r["side"])) for r in blocks[0]]
assert len(set(rules)) == 25
stats = list(blocks[0][0])[4:]
totals = {}
for rule, rows in zip(rules, zip(*blocks, strict=True), strict=True):
    totals[rule] = {k: sum(r[k] for r in rows) for k in stats}
    for r in rows:
        assert rule == "n%d-t%d-s%d" % (r["N"], r["T"], r["side"])
        assert r["cursor"] <= r["stock"]
        assert r["stock"] - r["cursor"] == r["logical"] - r["W"]
        assert r["D"] % 32 == 0
        assert r["M"] == 8 * r["N"] + 4 * (r["issued"] + r["hits"])
        assert r["S"] == r["D"] - r["M"] - r["R"] - r["W"]
        assert r["A"] == r["D"] // 16 - r["ops"]
if source.stem == "select":
    chosen = max(rules, key=lambda r: totals[r]["S"])
    freeze.write_text(chosen + "\n")
else:
    assert source.stem == "held"
    chosen = freeze.read_text().strip()
winner = totals[chosen]
print("BM8 traces", len(blocks), "fixed", chosen)
for k in ("free", "D", "S"):
    print(k, winner[k], "%.5f%%" % (100 * winner[k] / winner["B"]))
for k in ("D", "S", "A"):
    ceiling = sum(max(0, max(r[k] for r in block)) for block in blocks)
    print("envelope", k, ceiling, "%.5f%%" % (100 * ceiling / winner["B"]) if k != "A" else "ops")
print("winner", winner)
print("pass" if 100 * winner["S"] >= 6 * winner["B"] and winner["A"] > 0 else "STOP")
with out.open("w") as f:
    w = csv.writer(f, lineterminator="\n")
    w.writerow(["rule", *stats])
    for code, t in totals.items():
        w.writerow([code, *t.values()])
    w.writerow(["id", "maxD", "maxS", "maxA", *stats])
    for i, block in enumerate(blocks):
        maxima = [max(0, max(r[k] for r in block)) for k in ("D", "S", "A")]
        w.writerow([i, *maxima, *(block[rules.index(chosen)][k] for k in stats)])
