"""Check the F16 ranking from its receipts, independently of the proposal loops."""

import csv
import json
import math
from pathlib import Path

from prices import COMPOSITION_OVERLAP_ALPHA as ALPHA
from prices import EFF, X1, prices

ROOT = Path(__file__).parent / "results"


def load(file):
    return json.loads((ROOT / file).read_bytes())


def same(a, b):
    assert math.isclose(a, b, abs_tol=1e-8), (a, b)


def credit(net):
    return 0.4 * EFF * net * (1 - ALPHA if net > 0 else 1)


def main():
    full = load("f15/full.json")
    for receipt in ("train", "second"):
        old = load(f"f15/{receipt}.json")
        for k, d in old["groups"].items():
            assert d.items() <= full["groups"][k].items()
        assert (old["gaps"], old["active"]) == (full["gaps"], full["active"])
    bases = load("f16/base.json")
    data = load("f16/prices.json")
    old = load("f13/prices.json")
    ranks = list(csv.DictReader((ROOT / "f16/rank.tsv").open(), delimiter="\t"))
    assert len(ranks) == len(set(r["tag"] for r in ranks)) == 37
    options = [d["tag"] for d in ranks]
    for layout in ("D", "J"):
        b = bases[layout]
        (anchor,) = [
            p for p in old if (p["arm"], p["split"], p["layout"]) == ("FIUW8", "train", layout)
        ]
        same(b["8"]["saved"], anchor["corrected"])
        assert set(data[layout]) == set(options)
        for row in ranks:
            v = data[layout][row["tag"]]
            root = b[str(v["k"])]["cost"]
            for name in ("ceiling", "removed", "added"):
                amounts = list(v[name].values())
                assert min(amounts, default=0) >= 0
                same(sum(amounts), v["cost"][name])
            net = root["removed"] - root["added"] + v["cost"]["removed"] - v["cost"]["added"]
            same(v["total"], credit(net))
            delta = credit(net) - anchor["corrected"]
            same(delta, float(row["increment_" + layout]))
            assert v["at_low"] >= delta - 1e-9 and delta + 1e-9 >= v["at_high"]
            assert delta <= v["increment_ceiling"] + 1e-9
        # Recompute all the inputs of the top three without invoking quote.
        q = full["groups"]["8"]
        a = full["active"]
        p = prices(layout)
        u = p["issue"]
        cnt = [q[f"offset_{i:02}"] for i in range(64)]
        assert sum(cnt) == q["literal"]
        penalty = max(sum(cnt[(j + t) % 64] for t in range(7)) for j in range(64)) / q["literal"]
        for tag, n, j, h in [
            ("Vector-8n", q["tests"], q["changed"], q["literal"]),
            ("Repeat-8n", q["repeat"], q["repeat_site_changes"], q["repeat_lit"]),
            ("Offset-8n", 0, 0, 0),
        ]:
            v = data[layout][tag]
            narrow = q["shorts"] - q["complete"] - q["exit_other"] - 7 * h
            number = narrow * 0.85 * u + h * (8 * p["short"] - 20 * u)
            paid = u * (4 * n + 7 * h + q["exit_first"])
            paid += j * 0.6 * p["miss"] + 16 * (n - h) * p["hot"] + penalty * h * p["clk"]
            if h:
                paid += 3 * a["pages"] * u
            if tag.startswith("Repeat"):
                paid += 2 * q["first"] * u
            scale = X1 / b["8"]["output"] / 1e6
            same(v["cost"]["removed"], number * scale)
            same(v["cost"]["added"], paid * scale)
            print(layout, tag, round(v["increment"], 6), round(v["total"], 6))
    assert options[:3] == ["Repeat-8n", "Offset-8n", "Vector-8n"]
    print("37 prices per layout, 3 leading designs independently reproduced")


if __name__ == "__main__":
    main()
