"""Recompute the admission price from the full ordered stock and historical panels."""

import csv
import math
from pathlib import Path
import statistics as stats
import sys

FACTORS = {"text": 120.871 / 71.934, "wiki": 208.586 / 111.076, "pattern": 41.003 / 34.220}


def read(path):
    """Read preserved TSV rows with integers for every quantity."""
    with path.open() as f:
        return [
            {k: v if k in ("arm", "input") else int(v) for k, v in row.items()}
            for row in csv.DictReader(f, delimiter="\t")
        ]


def ratio(x, y):
    """Geometric ratio and two-sided log-t interval on five paired sums."""
    d = [math.log(a / b) for a, b in zip(x, y, strict=True)]
    assert len(d) == 5
    z = stats.mean(d)
    h = stats.stdev(d) * 2.776445 / math.sqrt(5)
    return f"{math.exp(z):.4f} [{math.exp(z - h):.4f}, {math.exp(z + h):.4f}]"


def key(row):
    """Match one block even in a repeated stream by retaining encounter order."""
    return tuple(row[k] for k in ("rows", "records", "primary"))


def charge(folder, name):
    """Project work without observing any proposed representation or decoder."""

    def panel(file):
        return [r for r in read(folder / (file + ".tsv")) if r["input"] == name]

    hist = panel("counts")
    calls = panel("historical")
    blocks = panel("historical-blocks")
    n = sum(r["rows"] for r in hist)
    assert len(calls) == 10 and len(blocks) == 10 * len(hist)
    assert len({c["bytes"] for c in calls}) == 1
    for c in calls:
        group = [b for b in blocks if (b["round"], b["arm"]) == (c["round"], c["arm"])]
        assert [key(b) for b in group] == [key(h) for h in hist]
        assert all(c[k] == sum(b[k] for b in group) for k in ("c", "e", "cw", "ew"))
    print(name, "blocks", len(hist), "rows", n, "decoded", calls[0]["bytes"])
    values = {}
    for arm in ("base", "historical"):
        group = [c for c in calls if c["arm"] == arm]
        assert [c["round"] for c in group] == list(range(5))
        v = {k: [c[k] / 1e6 for c in group] for k in ("c", "e", "cw", "ew", "wall")}
        v["ce"] = [(c["c"] + c["e"]) / 1e6 for c in group]
        v["t"] = [10 * c["ticks"] for c in group]
        values[arm] = v
        print(
            " ",
            arm,
            "medians",
            {k: round(stats.median(x), 3) for k, x in v.items()},
            "RSS KiB",
            stats.median(c["rss"] for c in group),
        )
    for k in ("c", "e", "ce"):
        print("  historical / stock", k, ratio(values["historical"][k], values["base"][k]))
    c0, e0, t = (stats.median(values["base"][k]) for k in ("c", "e", "t"))
    e30 = stats.median(values["historical"]["e"])
    # Estimate a reusable high-water allocation. 64 bytes per line, 2
    # for the end-of-batch map, plus a quarter MiB of builder scratch.
    lines = max(h["groups"] + h["exits"] for h in hist)
    peak = max(h["span"] for h in hist)
    retained = max(b["tt"] for b in blocks if b["arm"] == "historical")
    reservation = 66 * lines + 262144 + retained
    saving = 1 - reservation * len(hist) / (4 * n)
    print("  lines span tt reservation saving", lines, peak, retained, reservation, f"{saving:.5f}")
    proposed = c0 * FACTORS[name] + 0.12 * n / 1e6
    for discount in [1.0, 0.88]:
        e = discount * e30
        limit = c0 + e0 - e
        joint = (e + proposed) / (c0 + e0)
        pressure = 90 - (proposed - limit)
        print(
            "  allowance",
            discount,
            "E Cmax0 Cmax5 C joint",
            *(f"{v:.4f}" for v in [e, limit, limit - 0.05 * t, proposed, joint]),
        )
        if name == "text":
            print(f"  pressure remaining {pressure:.4f} ms")
    if name == "pattern":
        print("  guard only")
        return True
    cap = min(1.15 * (c0 + e0), c0 + e0 + 57 if name == "text" else math.inf)
    print(f"  minimum E30 reduction to fit {(1 - (cap - proposed) / e30) * 100:.2f}%")
    checks = [peak <= 65536, saving >= 0.30, joint <= 1.15, name != "text" or pressure >= 33]
    print("  span storage joint pressure", checks)
    return all(checks)


if __name__ == "__main__":
    dest = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent / "results"
    ok = [charge(dest, name) for name in FACTORS]
    print("admitted" if all(ok) else "STOP before construction")
