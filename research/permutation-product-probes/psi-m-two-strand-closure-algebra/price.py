"""Price the joint queue lower bound. No timing or route fitting."""

from collections import Counter
from csv import DictReader
from fractions import Fraction
import lzma
from math import isclose
from pathlib import Path
import re
import sys

BASE = Path(__file__).resolve().parent
A = BASE / "audit"
sys.path.insert(0, str(BASE.parents[1] / "composition-probes/fenced-prefix-links"))
import cost as c

SHORT = 3.00 / 4.881
BAND = c.MS["wiring"] * c.WEIGHT["wiring"]["weights"]["bands"] * 1e6 / (4 * 827858)
assert isclose(BAND, 3.76)


def _rows(name):
    with (A / f"{name}.rows").open() as f:
        data = [
            Counter({k: int(v) for k, v in line.items()}) for line in DictReader(f, delimiter=" ")
        ]
    counts = [list(map(int, r.split())) for r in (A / f"{name}.route").read_text().splitlines()]
    for i, (r, row) in enumerate(zip(data, counts, strict=True)):
        j, start, end, _, size, m, bands, _ = row
        assert i == j == r["id"] and r["out"] == size and r["bands"] == bands
        assert m == r["stock"] * r["m"] and r["shape"] == (r["n"] >= 4 * r["m"])
        r["first"] = int(end <= 2**28)
        r["seams"] = int((start >> 28) != ((end - 1) >> 28))
        if not (m or r["shape"]):
            assert r["q"] == r["pieces"] == 0
            continue
        assert 1 <= r["q"] <= r["m"] and r["d"] <= r["m"]
        assert r["nl"] + r["lit"] == r["m"]
        assert r["p"] + r["r"] == r["q"] + r["d"] + r["lost"] + r["wasted"]
        assert r["d"] + r["p"] == 1 + r["r"] + r["broken"] + r["repaired"]
        r["one"] = 1 + r["d"]
        r["any"] = r["q"] + max(r["d"], r["q"])
        r["fixed"] = max(r["any"], r["runs"], r["q"] + r["d"] + r["color"])
        assert r["p"] + r["r"] >= r["fixed"]
        r["sqcap"] = max(r["q"], r["any"] - bands)
        r["pairs"] = r["m"] // 2
        for t in (1, 2, 4, 8):
            r["eq"] += r[f"eq{t}"]
            r["miss"] += r[f"miss{t}"]
        r["archive"] = r["eq"] - r["miss"]
    if name == "wd":
        with (c.MAP / "results/block-costs.tsv").open() as f:
            for r, s in zip(data, DictReader(f, delimiter="\t"), strict=True):
                for x, y in (
                    ("id", "block"),
                    ("n", "n"),
                    ("out", "out_bytes"),
                    ("stock", "is_open"),
                    ("bands", "bands"),
                ):
                    assert r[x] == int(s[y])
                assert r["m"] * r["stock"] == int(s["m"])
    print("input blocks direct shape both neither seams output")
    print(
        name,
        len(data),
        sum(r["stock"] for r in data),
        sum(r["shape"] for r in data),
        sum(r["stock"] * r["shape"] for r in data),
        sum(not (r["shape"] or r["stock"]) for r in data),
        sum(r["seams"] for r in data),
        sum(r["out"] for r in data),
    )
    return data


def _sum(rows):
    total = Counter()
    for r in rows:
        total.update(r)
    return total


def _panel(label, rows):
    total = _sum(rows)
    keys = "n out m bands q d p r one any fixed sqcap lost wasted broken repaired color runs lit pieces nl pin pairs".split()
    print("panel blocks", " ".join(keys))
    print(label, len(rows), *(total[k] for k in keys))
    print("equal adjacent words per power, missed per power, totals archived missed corrected")
    print(
        *(total[f"{k}{n}"] for k in ("eq", "miss") for n in (1, 2, 4, 8)),
        total["archive"],
        total["miss"],
        total["eq"],
    )
    print("floor per row, fixed per row, actual excess above free floor")
    print(
        c.fmt(
            [
                total["any"] / total["m"],
                total["fixed"] / total["m"],
                (total["p"] + total["r"]) / total["any"] - 1,
            ]
        )
    )
    return total


def _decision(label, t):
    # Normalize prices to the transfer unit (one original physical row).
    # Only the full Wikidata panel represents four repeated streams.
    m = t["m"]
    old = c.WIRE * m + BAND * t["bands"]
    grant = t["pairs"] * (c.CHASE + SHORT)
    grant_hi = t["pairs"] * (c.CHASE + c.SPELL)
    need3 = c.need(0.97 * c.WALL) * m
    need10 = c.need(c.GOAL) * m
    print("budget", label, "old ns/m, half pairs ns/m, required ns/m")
    print(c.fmt([old / m, grant / m, need3 / m, need10 / m]))
    print("order floor; cost/m cap3 cap3-residual cap10 deficit3/m deficit3-residual/m")
    for k in ("one", "any", "fixed"):
        n = t[k]
        bill = BAND * n
        print(
            k,
            n,
            c.fmt(
                [
                    bill / m,
                    (old + grant - need3) / n,
                    (old + grant_hi - need3) / n,
                    (old + grant - need10) / n,
                    (bill + need3 - old - grant) / m,
                    (bill + need3 - old - grant_hi) / m,
                ]
            ),
        )
        if label in ["train", "held", "wd"]:
            assert bill + need3 > old + grant_hi
    if label == "wd":
        assert isclose(old * 4e-6, c.MS["wiring"])
        print("x4 core-ms old half half-residual need3 need10")
        print(c.fmt([4e-6 * v for v in [old, grant, grant_hi, need3, need10]]))
        print("x4 core-ms order charge deficit3 deficit3-residual deficit10")
        for k in ("one", "any", "fixed"):
            bill = BAND * t[k]
            print(
                k,
                c.fmt(
                    [
                        4e-6 * x
                        for x in (
                            bill,
                            bill + need3 - old - grant,
                            bill + need3 - old - grant_hi,
                            bill + need10 - old - grant,
                        )
                    ]
                ),
            )
        print(
            "second-only min recorded-cap, minimum r if p is D2, price caps at free old or keeping old"
        )
        print(
            t["sqcap"],
            t["any"] - t["p"],
            c.fmt([(old + grant - need3) / t["sqcap"], (grant - need3) / t["sqcap"]]),
        )
        no_visits = m * c.CHASE + (m - 1708051) * SHORT
        print(
            "fiction no chase or short, descriptor allowance deleting old wire vs retaining row term (core-ms)"
        )
        print(c.fmt([(no_visits + credit - need3) * 4e-6 for credit in [old, BAND * t["bands"]]]))


def _selection(name, panels):
    tables = {}
    with lzma.open(A / (name + ".splits.xz"), "rt") as f:
        for row in f:
            i, kind, w, b, n = row.split()
            for which in (int(i), 2):
                tables.setdefault((which, kind), Counter())[(int(w), int(b))] += int(n)
    print("P5 panel exact-pieces/relaxed-bands max-rows fraction-of-m next-width next-cost dual")
    for i, label, t in panels:
        for kind in ("piece", "band"):
            table = tables[i, kind]
            assert sum(w * n for (w, b), n in table.items()) == t["lit"]
            assert sum(b * n for (w, b), n in table.items()) == t["pieces"]
            rows = cost = 0
            for (w, b), n in sorted(table.items(), key=lambda z: Fraction(*z[0]), reverse=True):
                if rows + n * w < 8 * (cost + n * b):
                    extra = Fraction(rows - 8 * cost, 8 * b - w)
                    break
                rows += n * w
                cost += n * b
            else:
                raise AssertionError("no active budget constraint")
            lam = Fraction(w, 8 * b - w)
            bound = sum(n * max(0, v + lam * (v - 8 * c_)) for (v, c_), n in table.items())
            assert bound == rows + w * extra
            if kind == "piece":
                assert all(b1 == 1 for _, b1 in table)
                bound = rows + w * int(extra)
            print(label, kind, f"{float(bound):.4f}", f"{float(bound / t['m']):.8f}", w, b, lam)
            if kind == "band":
                assert 4 * bound < t["m"]


def _old(filename, t):
    raw = (BASE / filename).read_text()
    assert len(re.findall("eq_w=", raw)) == 5
    assert sum(map(int, re.findall(r"eq_w=\s*(\d+)", raw))) == t["archive"]
    assert int(re.search(r"m_total=(\d+)", raw)[1]) == t["m"]
    primary = re.findall(r"D1=\s*(\d+).*?D2=\s*(\d+)", raw)
    assert int(primary[0][0]) == t["d"]
    assert int(primary[0][1]) == t["p"] and int(primary[1][1]) == t["r"]


def main():
    """Check frozen raw counts before recomputing every decision."""
    print("W goal kappa overlap chase short residual wire band")
    print(c.fmt([c.WALL, c.GOAL, c.K, c.A, c.CHASE, SHORT, c.SPELL, c.WIRE, BAND]))
    raw = _rows("wd")
    active = [r for r in raw if r["stock"]]
    train = _panel("train", active[:117])
    held = _panel("held", active[117:])
    wd = _panel("wd", active)
    _old("results-wikidata.txt", wd)
    for label, t in (("train", train), ("held", held), ("wd", wd)):
        _decision(label, t)
    _selection("wd", [(0, "train", train), (1, "held", held), (2, "wd", wd)])
    d = _rows("prefix")
    assert sum(r["first"] for r in d) == 437
    old = [r for r in d if r["first"] and r["shape"]]
    assert len(old) == 229
    _old("results-distinct.txt", _panel("archived-c00", old))
    _panel("joined-shape", [r for r in d if r["shape"]])
    dx = _panel("joined-direct", [r for r in d if r["stock"]])
    _decision("joined-direct", dx)
    _selection("prefix", [(2, "joined-direct", dx)])


if __name__ == "__main__":
    main()
