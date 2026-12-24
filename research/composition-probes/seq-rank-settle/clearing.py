"""Price the changed initialization volume using #3998's warm-store rate, without rescoring."""

import csv
from pathlib import Path
from statistics import median
from score import interval

RESULTS = Path(__file__).resolve().parent / "results"


def sensitivity():
    """Give U free stores at the prior transfer price. This is a counterfactual only."""
    with (RESULTS / "small-coverage.txt").open() as f:
        counts = {
            r["variant"]: int(r["resized_bytes"])
            for r in csv.DictReader(f, delimiter=" ")
            if r["corpus"] == "wikidata"
        }
    with (RESULTS / "small.tsv").open() as f:
        rows = [r for r in csv.DictReader(f, delimiter="\t") if r["input"] == "wikidata"]
    print("layout U_ms old_two_percent_ms break_even_GB_s remove credit_ms modeled_ratio lo hi")
    for layout in ("default", "jcc"):

        def ms(arm):
            return [
                sum(
                    int(r["ns"])
                    for r in rows
                    if (r["layout"], r["group"], r["arm"]) == (layout, str(i), arm)
                )
                / 2e6
                for i in range(24)
            ]

        base, updated = ms("B"), ms("U")
        old_line = median(updated) * 0.02
        rate = counts["U"] / (old_line * 1e6)
        for name, n in (("increment", counts["U"] - counts["P"]), ("all", counts["U"])):
            credit = n / 45e6
            ratio = interval([(y - credit) / x for y, x in zip(updated, base, strict=True)])
            print(
                layout,
                f"{median(updated):.5f}",
                f"{old_line:.5f}",
                f"{rate:.5f}",
                name,
                *(f"{v:.5f}" for v in (credit, *ratio)),
            )


if __name__ == "__main__":
    sensitivity()
