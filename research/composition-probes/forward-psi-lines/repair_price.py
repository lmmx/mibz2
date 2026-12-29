"""Reprice the named hot-loop costs from the first relay evidence only."""

from pathlib import Path
import statistics as stats

from price import FACTORS, read

where = Path(__file__).resolve().parent / "results"
all_calls = read(where / "relay.tsv")
observations = read(where / "counts.tsv")
for name in FACTORS:
    calls = [r for r in all_calls if r["input"] == name]
    arm = [r for r in calls if r["arm"] == "relay"]
    base = [r for r in calls if r["arm"] == "base"]
    n = sum(r["rows"] for r in observations if r["input"] == name)
    assert len(arm) == len(base) == 5
    assert [r["round"] for r in arm] == [r["round"] for r in base]

    def project(extra, factor, a=arm, b=base, rows=n):
        """Hold each pair fixed and change the named costs in ns."""
        return stats.geometric_mean(
            (x["c"] + rows * extra + x["e"] * factor) / (y["c"] + y["e"])
            for x, y in zip(a, b, strict=True)
        )

    def threshold(extra):
        """First reduction in 1% steps satisfying the original comparison."""
        return next(k for k in range(101) if project(extra, 1 - k / 100) <= 1.10)

    print(name, "additional C ms", round(n * 1e-7, 4))
    print(
        "  first whole percent E reduction meeting 1.10 at unchanged C, plus 0.10 ns/row",
        threshold(0),
        threshold(0.10),
    )
    print(
        "  no E saving, 25% E saving, E free at extra cost",
        *(round(project(0.10, s), 5) for s in [1, 0.75, 0]),
    )
