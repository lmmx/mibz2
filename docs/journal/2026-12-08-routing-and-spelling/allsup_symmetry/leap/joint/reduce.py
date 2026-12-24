from pathlib import Path
import csv, sys


def read(path):
    with path.open() as f:
        return list(csv.DictReader(f))


def write(path, rows):
    with path.open("w") as f:
        w = csv.DictWriter(f, list(rows[0]), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


ref = Path("docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/reread")
old = read(ref / "blocks.csv")
raw = read(Path(sys.argv[1]))
out = Path(sys.argv[2])
out.mkdir(exist_ok=True, parents=True)
assert len(old) == 233 and len(raw) == 699
blocks = []
totals = []
for j, a in enumerate(old):
    rows = [{k: int(x) for k, x in p.items()} for p in raw[3 * j : 3 * j + 3]]
    for mode, r in enumerate(rows):
        assert r["block"] == j + 1 and r["mode"] == mode
        assert all(r[k] == int(a[k]) for k in ("block", "crc", "m"))
        assert r["dropped"] + r["steps"] == r["m"]
        assert sum(r[k] for k in ["stores", "fetch", "edge", "word", "storage"]) == r["total"]
        assert r["down"] >= r["lookups"] >= r["dropped"]
    assert rows[0]["total"] == int(a["wire_stock"])
    assert all(rows[1][k] == rows[2][k] for k in ("full", "none", "mixed", "down"))
    blocks.append(rows[2] | {"stock": rows[0]["total"], "ordinal": rows[1]["total"]})
for i, arm in enumerate(("stock", "ordinal", "contract")):
    tab = {"arm": arm}
    for k in list(raw[0])[2:]:
        if k != "mode":
            tab[k] = sum(int(r[k]) for r in raw[i::3])
    tab["saved"] = sum(r["stock"] for r in blocks) - tab["total"]
    tab["wins"] = sum(int(r["total"]) < b["stock"] for r, b in zip(raw[i::3], blocks))
    totals.append(tab)
assert sum(totals[2][k] for k in ("full", "none", "mixed")) == 827858
write(out / "blocks.csv", blocks)
write(out / "summary.csv", totals)
