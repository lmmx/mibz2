"""Score the two-stage exit graph strictly against the archived timing decision."""

import itertools
from pathlib import Path
import statistics as stats
import sys

from price import FACTORS, key, read


def price(folder, name):
    """Check exact tile totals, count slots, charge an additional line per exit."""

    def chosen(file):
        return [x for x in read(folder / (file + ".tsv")) if x["input"] == name]

    hist = chosen("counts")
    tiles = chosen("tiles")
    direct, relay, space = [], [], []
    groups = itertools.groupby(tiles, key=lambda r: r["block"])
    for i, (block, (j, group)) in enumerate(zip(hist, groups, strict=True)):
        assert i == j
        rows = list(group)
        assert len(rows) == block["tiles"]
        assert sum(r["lines"] for r in rows) == block["groups"]
        assert sum(r["quota"] for r in rows) == block["exits"]
        end = 0
        for r in rows:
            assert key(block) == key(r)
            assert r["begin"] == end and r["end"] > end
            end = r["end"]
            n = r["rows"]
            assert r["quota"] == 1 + end * 511 // n - r["begin"] * 511 // n
        assert end == block["rows"]
        initial = max((r["lines"] + r["quota"]) * 32 for r in rows)
        assert initial == block["span"]
        direct.append(initial)
        sizes = [r["lines"] + (r["quota"] + 29) // 30 for r in rows]
        relay.append(32 * max(sizes))
        space.append(sum(sizes) + 512)
    assert sum(x > 65536 for x in direct) == {"text": 0, "wiki": 3, "pattern": 0}[name]
    n = sum(h["rows"] for h in hist)
    calls = chosen("historical")
    actual = max(x["tt"] for x in chosen("historical-blocks") if x["arm"] == "historical")
    memory = 32768 * 66 + 262144 + actual
    cut = 1 - memory * len(hist) / (4 * n)
    print(
        name,
        "blocks",
        len(hist),
        "tiles",
        len(tiles),
        "direct and relay maximum span",
        max(direct),
        max(relay),
        "peak total lines",
        max(space),
        "charged bytes",
        memory,
        "cut",
        f"{cut:.5f}",
    )
    for i, (a, b) in enumerate(zip(direct, relay, strict=True)):
        if a > 65536:
            print("  original counterexample", key(hist[i]), a, b, "slots")

    def med(arm, k):
        times = [x[k] for x in calls if x["arm"] == arm]
        assert len(times) == 5
        return stats.median(times) / 1e6

    c0, e0, e30 = med("base", "c"), med("base", "e"), med("historical", "e")
    total = med("base", "ticks") * 1e7
    charge = 100 * 512 * len(hist) / 1e6
    proj = c0 * FACTORS[name] + 0.12 * n / 1e6
    for discount in [1.0, 0.88]:
        e = e30 * discount + charge
        room = c0 + e0 - e
        joint = (proj + e) / (c0 + e0)
        print(
            "  allowance",
            discount,
            "added E Cmax0 Cmax5 C joint",
            *(f"{x:.4f}" for x in [charge, e, room, room - 0.05 * total, proj, joint]),
        )
    pressure = 90 + room - proj
    if name == "text":
        print(f"  pressure remaining {pressure:.4f} ms")
    if name == "pattern":
        print("  guard only")
        return True
    tests = [
        max(relay) <= 65536,
        max(space) <= 32768,
        cut >= 0.30,
        joint <= 1.15,
        name != "text" or pressure >= 33,
    ]
    print("  span capacity storage joint pressure", tests)
    return all(tests)


if __name__ == "__main__":
    dest = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent / "results"
    result = [price(dest, name) for name in FACTORS]
    print("admitted" if all(result) else "STOP before construction")
