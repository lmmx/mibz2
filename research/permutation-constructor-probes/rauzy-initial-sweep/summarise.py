"""Summarise complete five-round paired C+E rows; no selective block exclusions."""

import csv
import statistics
from pathlib import Path

ROOT = Path(__file__).parent
FAMILIES = ("text", "runs", "pattern", "random", "records")
ARMS = ("reference", "sweep1", "sweep2", "open")


def main():
    """Validate complete rows and write the frozen comparisons."""
    summary = []
    ratios = []
    for family in FAMILIES:
        with (ROOT / "data" / f"{family}.tsv").open() as source:
            rows = list(csv.DictReader(source, delimiter="\t"))
        assert rows and all(row["exact"] == "true" for row in rows)
        assert {row["arm"] for row in rows} == set(ARMS)
        blocks = len({row["block"] for row in rows})
        assert len(rows) == blocks * 5 * len(ARMS)
        assert len({(r["round"], r["block"], r["arm"]) for r in rows}) == len(rows)
        totals = {}
        for arm in ARMS:
            selected = [r for r in rows if r["arm"] == arm]
            rounds = []
            for rnd in range(5):
                subset = [r for r in selected if int(r["round"]) == rnd]
                assert len(subset) == blocks
                rounds.append(
                    {
                        k: sum(int(r[k]) for r in subset)
                        for k in (
                            "construct_ns",
                            "emit_ns",
                            "total_ns",
                            "steps",
                            "paid",
                            "sweep_steps",
                        )
                    }
                )
            totals[arm] = [r["total_ns"] for r in rounds]
            summary.append(
                {
                    "family": family,
                    "arm": arm,
                    "blocks": blocks,
                    **{
                        k.replace("_ns", "_ms"): statistics.median(r[k] for r in rounds) / 1e6
                        for k in ("construct_ns", "emit_ns", "total_ns")
                    },
                    "steps": rounds[0]["steps"],
                    "paid": rounds[0]["paid"],
                    "sweep_steps": rounds[0]["sweep_steps"],
                    "max_grammar_bytes": max(int(r["grammar_capacity_bytes"]) for r in selected),
                    "max_terminal_bytes": max(int(r["terminal_capacity_bytes"]) for r in selected),
                }
            )
        for arm in ARMS[1:]:
            paired = [a / b for a, b in zip(totals[arm], totals["reference"])]
            ratios.append(
                {
                    "family": family,
                    "arm": arm,
                    **{f"round{i}": ratio for i, ratio in enumerate(paired)},
                    "median": statistics.median(paired),
                    "min": min(paired),
                    "max": max(paired),
                }
            )
    for name, values in (("summary", summary), ("ratios", ratios)):
        with (ROOT / "data" / f"{name}.tsv").open("w") as output:
            writer = csv.DictWriter(output, list(values[0]), delimiter="\t", lineterminator="\n")
            writer.writeheader()
            writer.writerows(values)
    for arm in ("sweep1", "sweep2"):
        selected = [r for r in ratios if r["arm"] == arm]
        passed = all(
            r["median"] <= (0.95 if r["family"] in ("text", "runs") else 1.05)
            and (r["max"] < 1 if r["family"] in ("text", "runs") else True)
            for r in selected
        )
        print(arm, "LOCAL_SCREEN_PASS" if passed else "NO_ESTABLISHED_GAIN")
        for r in selected:
            print(r["family"], f"{r['median']:.6f}", f"[{r['min']:.6f}, {r['max']:.6f}]")


if __name__ == "__main__":
    main()
