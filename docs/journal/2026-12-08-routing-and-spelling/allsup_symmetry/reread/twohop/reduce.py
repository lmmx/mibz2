"""Reconcile both stock scopes and min8 with the earlier 233-block replay."""

from pathlib import Path
import csv, sys

here = Path(__file__).resolve().parent
prior = here.parents[1] / "reread"


def read(file):
    with file.open() as stream:
        return list(csv.DictReader(stream))


def write(path, rows):
    with path.open("w") as stream:
        w = csv.DictWriter(stream, fieldnames=list(rows[0]), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


src = read(Path(sys.argv[1]))
out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
old = read(prior / "blocks.csv")
assert len(old) == 233
source = {}
for row in src:
    v = {k: int(x) for k, x in row.items()}
    b = v["block"]
    assert 1 <= b <= len(old)
    assert all(old[b - 1][k] == row[k] for k in ("block", "crc", "m"))
    k = (v["arm"], v["mode"], v["offset"])
    assert b not in source.setdefault(k, {})
    source[k][b] = v
    assert sum(v[n] for n in "old dir fetch put edge word storage".split()) == v["total"]

names = {
    (0, 0): "stock",
    (1, 0): "min8",
    (2, 0): "current",
    (3, 0): "next",
    (0, 1): "wire_stock",
    (2, 1): "wire_current",
    (3, 1): "wire_next",
    (2, 2): "replay_current",
    (3, 2): "replay_next",
}
assert len(source) == len(names) * 3
columns = "m gathers old dir fetch put edge word storage total".split()
summary = []
for offset in (0, 341, 683):
    for (arm, mode), name in names.items():
        group = source[arm, mode, offset]
        stock = source[0, int(bool(mode)), offset]
        assert len(group) == 233
        r = dict(layout=name, offset=offset)
        r.update({k: sum(v[k] for v in group.values()) for k in columns})
        diffs = [stock[b]["total"] - v["total"] for b, v in group.items()]
        r.update(saved=sum(diffs), wins=sum(d > 0 for d in diffs))
        if arm < 2:
            ref = read(prior / ("wiring.csv" if mode else "summary.csv"))
            (t,) = [
                v
                for v in ref
                if v["layout"] == name.removeprefix("wire_") and int(v["base"]) == offset
            ]
            assert all(r[k] == int(t[k]) for k in ("edge", "word", "storage", "total"))
            if mode:
                assert r["put"] == int(t["stores"])
            if not offset:
                assert all(v["total"] == int(old[b - 1][name]) for b, v in group.items())
        summary.append(r)
blocks = []
for b, line in enumerate(old, 1):
    r = {k: line[k] for k in ("block", "crc", "m")}
    r.update({name: source[a, m, 0][b]["total"] for (a, m), name in names.items()})
    blocks.append(r)
write(out / "blocks.csv", blocks)
write(out / "summary.csv", summary)
