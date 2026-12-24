"""Cross-check against archived controls. Write small tables from the raw replays."""

from pathlib import Path
import csv
import sys

here = Path(__file__).resolve().parent
stock = here.parents[1] / "open_walk_skip"


def read(p):
    with open(p) as f:
        return [{k: int(v) for k, v in row.items()} for row in csv.DictReader(f)]


def save(name, rows):
    with (out / name).open("w") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0]), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


mix, ir = map(read, sys.argv[1:3])
out = Path(sys.argv[3])
out.mkdir(parents=True, exist_ok=True)
ref = [r for r in read(stock / "lane_scale.csv") if r["k"] == 4]
counts = [r for r in read(stock / "instruction/scale.csv") if r["k"] == 4]
assert len(ir) == len(ref) == len(counts) == 233 and len(mix) == 233 * 3 * 7
data = {(r["block"], r["arm"], r["base"]): r for r in mix}
assert len(data) == len(mix)
columns = "stock min8 header7 page24 parity halves stripes".split()
blocks = []
for i, (p, q, u) in enumerate(zip(ref, counts, ir), 1):
    assert p["block"] == i and u["k"] == 4
    assert all(p[k] == q[k] == u[k] for k in ["block", "m", "crc"])
    assert (u["ordinary"], u["assembly"]) == (q["walk"], q["assembly"])
    r = data[i, 0, 0]
    assert all(p[k] == r[k] for k in ["solo", "edge", "total"])
    assert p["dict"] == r["word"] and p["control"] == r["controls"]
    assert u["used"] == data[i, 2, 0]["escapes"]
    b = {k: p[k] for k in ("block", "crc", "m")}
    for j, name in enumerate(columns):
        b[name] = data[i, j, 0]["total"]
    b.update(map_reads=data[i, 1, 0]["map_reads"])
    b.update(
        {k: data[i, 2, 0][k] for k in ("payload", "escapes", "side_reads", "peak", "fragments")}
    )
    b.update({k: u[k] for k in ("ordinary", "pack", "walk", "assembly")})
    blocks.append(b)

summary = []
for j, name in enumerate(columns):
    for base in (0, 341, 683):
        rows = [data[i, j, base] for i in range(1, 234)]
        change = []
        for v in rows:
            p = data[v["block"], 0, base]
            assert all(p[k] == v[k] for k in ("m", "crc", "bands", "controls"))
            assert v["total"] == v["edge"] + v["word"] + v["storage"]
            change.append(p["total"] - v["total"])
        row = dict(layout=name, base=base)
        for k in list(rows[0])[4:]:
            row[k] = (max if k in ("peak", "max_aliases") else sum)(r[k] for r in rows)
        row.update(
            max_escapes=max(r["escapes"] for r in rows),
            saved=sum(change),
            wins=sum(d > 0 for d in change),
            ties=change.count(0),
        )
        summary.append(row)
save("summary.csv", summary)
for r in summary:
    print(
        r["layout"],
        r["base"],
        r["total"],
        r["wins"],
        r["saved"],
        round(100 * r["saved"] / (r["saved"] + r["total"]), 3),
    )
extra = sum(r["walk"] - r["ordinary"] for r in ir)
conversion = sum(r["pack"] for r in ir)
saved = sum(r["stock"] - r["header7"] for r in blocks)
print(
    "Extra walk, conversion, Ir per fill at base 0",
    extra,
    conversion,
    extra / saved,
    (extra + conversion) / saved,
)
print(
    "Minimum map reads per saved fill",
    sum(r["map_reads"] for r in blocks) / sum(r["stock"] - r["min8"] for r in blocks),
)
for d in (7, 16):
    same = [r for r in read(here / "tiles.csv") if r["width"] == d]
    assert len(same) == 6 * d
    for k in ("bad", "lower", "full_bad"):
        sums = [sum(r[k] for r in same if r["offset"] == t) for t in range(d)]
        free = sum(min(r[k] for r in same if r["block"] == b) for b in {r["block"] for r in same})
        print("Tile", d, k, "zero/best fixed/best per block", sums[0], min(sums), free)

post = read(sys.argv[4])
wire = read(sys.argv[5])
assert len(post) == 233 and len(wire) == 233 * 9
for b, p in zip(blocks, post):
    assert all(b[k] == p[k] for k in ("block", "crc", "m"))
    assert b["map_reads"] == p["probes"] and p["optimal"] <= p["lru"]
    b.update(optimal=p["optimal"], lru=p["lru"])
    assert p["lines"] == (p["m"] + 15) // 16 and p["scratch"] == (p["m"] // 2 + 15) // 16
print(
    "Optimal, LRU, two warm allowances, compulsory matching net",
    sum(v["optimal"] for v in post),
    sum(v["lru"] for v in post),
    8192 * len(post),
    sum(2 * v["lines"] + v["scratch"] - 8192 for v in post),
)
fused = []
wmap = {(v["block"], v["mode"], v["base"]): v for v in wire}
assert len(wmap) == len(wire)
for mode, name in enumerate(("stock", "split_only", "split_map")):
    for base in (0, 341, 683):
        rows = [wmap[i, mode, base] for i in range(1, 234)]
        changes = []
        for b, v in zip(blocks, rows):
            assert all(b[k] == v[k] for k in ("block", "crc", "m"))
            assert v["total"] == sum(v[k] for k in ("stores", "scratch", "edge", "word", "storage"))
            changes.append(wmap[v["block"], 0, base]["total"] - v["total"])
            if base == 0:
                b["wire_" + name] = v["total"]
        r = dict(layout=name, base=base)
        r.update(
            {
                k: sum(v[k] for v in rows)
                for k in ("stores", "scratch", "edge", "word", "storage", "total")
            }
        )
        r.update(saved=sum(changes), wins=sum(d > 0 for d in changes), ties=changes.count(0))
        print(r)
        fused.append(r)
save("wiring.csv", fused)
save("blocks.csv", blocks)
