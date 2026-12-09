"""Apply Appendix A to the complete immutable-component composition screen."""

import csv
import statistics
from pathlib import Path

ROOT = Path(__file__).parent / "data" / "combined"
FAMILIES = ("text", "runs", "pattern", "random", "records")
ARMS = ("reference", "dedup", "combined1", "combined2", "open")


def main():
    """Validate complete rows and write the frozen comparisons."""
    summaries = []
    comparisons = []
    controls = []
    for family in FAMILIES:
        with (ROOT / f"{family}.tsv").open() as source:
            rows = list(csv.DictReader(source, delimiter="\t"))
        assert rows and all(r["exact"] == "true" for r in rows)
        blocks = len({r["block"] for r in rows})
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
            summaries.append(
                {
                    "family": family,
                    "arm": arm,
                    "blocks": blocks,
                    **{
                        k.replace("_ns", "_ms"): statistics.median(r[k] for r in rounds) / 1e6
                        for k in ("construct_ns", "emit_ns", "total_ns")
                    },
                    **{k: rounds[0][k] for k in ("steps", "paid", "sweep_steps")},
                    "max_grammar_bytes": max(int(r["grammar_capacity_bytes"]) for r in selected),
                    "max_terminal_bytes": max(int(r["terminal_capacity_bytes"]) for r in selected),
                }
            )
        for control in ("reference", "dedup"):
            spread = max(totals[control]) / min(totals[control])
            controls.append(
                {"family": family, "arm": control, "spread": spread, "valid": spread <= 1.25}
            )
            for arm in ("combined1", "combined2"):
                paired = [a / b for a, b in zip(totals[arm], totals[control])]
                comparisons.append(
                    {
                        "family": family,
                        "control": control,
                        "arm": arm,
                        **{f"round{i}": x for i, x in enumerate(paired)},
                        "median": statistics.median(paired),
                        "min": min(paired),
                        "max": max(paired),
                    }
                )
    for name, rows in (("summary", summaries), ("ratios", comparisons), ("controls", controls)):
        with (ROOT / f"{name}.tsv").open("w") as output:
            writer = csv.DictWriter(output, list(rows[0]), delimiter="\t", lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
    valid = all(r["valid"] for r in controls)
    print("controls", "VALID" if valid else "UNRESOLVED")
    for arm in ("combined1", "combined2"):
        for control in ("reference", "dedup"):
            selected = [r for r in comparisons if r["arm"] == arm and r["control"] == control]
            development = ("text", "runs") if control == "reference" else ("text",)
            passed = all(
                r["median"] <= (0.95 if r["family"] in development else 1.05)
                and (r["max"] < 1 if r["family"] in development else True)
                for r in selected
            )
            verdict = "UNRESOLVED" if not valid else ("PASS" if passed else "NO_ESTABLISHED_GAIN")
            print(arm, "vs", control, verdict, "ratio_bar_pass=", passed)
            for r in selected:
                print(r["family"], f"{r['median']:.6f}", f"[{r['min']:.6f}, {r['max']:.6f}]")


if __name__ == "__main__":
    main()
