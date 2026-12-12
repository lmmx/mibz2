"""Verify pinned block/group, setter and measured-range totals; summarize the census."""
import csv
from pathlib import Path
import sys

here = Path(__file__).resolve().parent
horizon = here.parents[2] / "docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/horizon"

def numeric_rows(path):
    with path.open() as f:
        return [{k: int(v) for k, v in row.items()} for row in csv.DictReader(f)]

rows = numeric_rows(Path(sys.argv[1]))
six = {0, 2, 85, 143, 207, 210}
ids = {r["block"] for r in rows}
assert ids in (six, set(range(233)))
assert len(rows) == 10 * len(ids)
phases = list(csv.DictReader((horizon.parent / "induction/phases.csv").open()))
old = {r["block"]: r for r in numeric_rows(horizon / "blocks.csv") if r["limit"] == 16}
names = ("pop", "insert", "tie", "width", "word")
for block in ids:
    selected = [r for r in rows if r["block"] == block]
    assert {(r["multi"], r["phase"]) for r in selected} == {(m,p) for m in (0,1) for p in range(5)}
    tally = [r for r in selected if r["phase"] == 0]
    for new_key, old_key in (("cuts","steps"), ("groups","snapshots"), ("ties","ties"), ("residual","carry")):
        assert sum(r[new_key] for r in tally) == old[block][old_key]
    assert next(r["groups"] for r in tally if not r["multi"]) == old[block]["single"]
    for r in selected:
        assert r["raw"] == (2*r["cuts"], 4*r["cuts"], 4*r["ties"], r["cuts"]-r["ties"], r["cuts"])[r["phase"]]
        assert r["raw"] == sum(r[k] for k in ("overwritten","dead","restored","publish"))
        assert r["publish"] <= r["per_cut"] <= r["raw"]
receipt = "all" if len(ids) == 233 else "six"
move = {}
for r in phases:
    if r["scope"] == receipt and r["phase"] == "elim":
        move[r["part"]] = int(r["Ir"])
for multi in (0,1):
    print("multi =", multi)
    for phase, name in enumerate(names):
        selected = [r for r in rows if r["multi"] == multi and r["phase"] == phase]
        def total(key):
            return sum(r[key] for r in selected)
        if phase == 0:
            print("groups, cuts, x, ties, carries:", *(total(k) for k in ("groups","cuts","x","ties","residual")))
            weighted = (24*total("x"), 26*(total("cuts")-total("x")), 28*total("ties"))
            if multi == 0:
                single = weighted
            else:
                assert tuple(a+b for a,b in zip(single,weighted)) == tuple(move[k] for k in ("move_x","move_y","tie_extra"))
                print("multi covered Ir:", sum(weighted))
        print(name, *(total(k) for k in ("raw","per_cut","publish","overwritten","dead","restored")))
