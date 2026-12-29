"""Score the fixed-cost comparison, including memory retained on ordinary paths."""

import hashlib
import math
from pathlib import Path
import statistics as stats
import sys

from price import FACTORS, key, ratio, read


def score(folder, variant, name):
    """Pair raw entries, match the separate full-link check, and price a real reader."""

    def panel(label):
        return [row for row in read(folder / (label + ".tsv")) if row["input"] == name]

    original = panel("counts")
    calls = panel(variant)
    blocks = panel(variant + "-blocks")
    checks = [
        r.split()
        for r in (folder / (variant + "-checks.txt")).read_text().splitlines()
        if r.startswith(name + " 0 ")
    ]
    assert len(checks) == 1
    check = checks[0]
    n = sum(b["rows"] for b in original)
    assert check[2:6] == [variant, "checked", str(len(original)), str(n)]
    assert check[8:10] == ["refusals", "0"]
    assert len(calls) == 10 and len(blocks) == 10 * len(original)
    assert len({c["bytes"] for c in calls}) == 1
    for c in calls:
        matched = [b for b in blocks if (b["round"], b["arm"]) == (c["round"], c["arm"])]
        assert [key(b) for b in matched] == [key(b) for b in original]
        assert all(sum(b[k] for b in matched) == c[k] for k in ("c", "e", "cw", "ew"))
        digest = "\n".join("OK %d %d %d" % key(b) for b in matched)
        assert hashlib.sha256(digest.encode()).hexdigest() == check[-1]
        assert str(c["bytes"]) == check[7]
    print(name, "blocks", len(original), "rows", n, "delivered", calls[0]["bytes"])
    values = {}
    for arm in ["base", variant]:
        rows = [c for c in calls if c["arm"] == arm]
        assert [c["round"] for c in rows] == list(range(5))
        v = {k: [c[k] / 1e6 for c in rows] for k in ("c", "e", "cw", "ew", "wall")}
        v["ce"] = [(c["c"] + c["e"]) / 1e6 for c in rows]
        v["t"] = [10 * c["ticks"] for c in rows]
        values[arm] = v
        memory = [
            max(b[k] for b in blocks if b["arm"] == arm) for k in ("tt", "other", "seg", "out")
        ]
        print(" ", arm, "medians", {k: round(stats.median(a), 4) for k, a in v.items()})
        print(
            "  peak capacities TT, other, segments, output",
            *memory,
            "median RSS KiB",
            stats.median(c["rss"] for c in rows),
        )
    for k in ("c", "e", "ce", "t", "wall"):
        print(" ", k, ratio(values[variant][k], values["base"][k]))

    def m(a, k):
        return stats.median(values[a][k])

    c0, e0, t = (m("base", k) for k in ("c", "e", "t"))
    c, e = m(variant, "c"), m(variant, "e")
    # Includes the full 256 KiB allowance in addition to the aligned
    # words and tags, so builder stack scratch is charged as well.
    budget = 32768 * 66 + 262144
    assert memory[1] + 32768 <= budget
    cut = 1 - (budget + memory[0]) * len(original) / (4 * n)
    pressure = 90 - ((c + e) - (c0 + e0))
    limit = c0 + e0 - e
    rel = math.exp(
        stats.mean(
            math.log(x / y)
            for x, y in zip(values[variant]["ce"], values["base"]["ce"], strict=True)
        )
    )
    print(
        "  cut",
        f"{cut:.5f}",
        "Cmax0 Cmax5 Cmax10%excess actual joint",
        *(f"{v:.4f}" for v in [limit, limit - 0.05 * t, 1.10 * (c0 + e0) - e, c, rel]),
    )
    if name == "text":
        print(f"  pressure remaining {pressure:.4f} ms")
    if name == "pattern":
        print("  guard only")
        return True
    tests = [cut >= 0.30, rel <= 1.10, name != "text" or pressure >= 33]
    print("  storage joint pressure", tests)
    return all(tests)


if __name__ == "__main__":
    result = [score(Path(sys.argv[1]), sys.argv[2], name) for name in FACTORS]
    print("streaming screen", all(result))
