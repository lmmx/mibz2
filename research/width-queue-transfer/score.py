"""Score only a complete, verified cooperative directory from the registered pin."""

import json
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "bench"))
import coop_measure as measure  # noqa: E402
import cooperative as coop  # noqa: E402

PLAN = ROOT / "bench/cooperative/bench-width-queue-i9.json"
DIGEST = "8ce2b0adf3117fb8-0000000000042fc4"


def arm_score(rows):
    """Summarize one layout and arm across both batches."""
    wall = median(x["wall"] for x in rows)
    return dict(
        wall_ms=wall * 1000,
        gb_s=0.838800784 / wall,
        cpu_s=median(x["cpu"] for x in rows),
        rss_median_kib=median(x["rss_kb"] for x in rows),
        rss_peak_kib=max(x["rss_kb"] for x in rows),
    )


def compare(plan, batches):
    """Validate the paired grid and apply the prespecified decision rule."""
    samples = measure.verify_grid(plan, batches)
    if any(
        s["hash"] != DIGEST
        or type(s["rss_kb"]) is not int
        or s["rss_kb"] <= 0
        or isinstance(s["wall"], bool)
        or isinstance(s["cpu"], bool)
        for s in samples
    ):
        raise ValueError("unexpected output identity, time or memory reading")
    results = {}
    for build, suffix in (("default", ""), ("jcc32", "32")):

        def series(arm):
            return [s for s in samples if s["arm"].split("@")[0] == arm + suffix]

        ctrl, width = series("base"), series("width")
        if not ctrl or [x["round"] for x in ctrl] != [x["round"] for x in width]:
            raise ValueError("unpaired arms")
        ratios = [r["wall"] / c["wall"] for r, c in zip(width, ctrl)]
        price = plan["prediction"][build]["wall_ratio"]
        results[build] = dict(
            control=arm_score(ctrl),
            candidate=arm_score(width),
            pairs=len(ratios),
            wins=sum(x < 1 for x in ratios),
            wall_ratio=median(ratios),
            cpu_ratio=median(r["cpu"] / c["cpu"] for r, c in zip(width, ctrl)),
            wall_sum_ratio=sum(s["wall"] for s in width) / sum(s["wall"] for s in ctrl),
            forecast_ratio=price,
            miss_points=100 * (median(ratios) - price),
            ratios=ratios,
        )
    keep = results["default"]["wall_ratio"] <= 0.99 and results["jcc32"]["wall_ratio"] < 1
    return dict(verdict="KEEP" if keep else "STOP", builds=results)


def readback(directory, pin):
    """Reject partial evidence and verify the registration before scoring."""
    plan = json.loads(PLAN.read_bytes())
    digest = coop.registration_digest(plan)
    identity = json.loads((directory / "identity.json").read_bytes())
    report = json.loads((directory / "completeness.json").read_bytes())
    if (
        json.loads((directory / "plan.json").read_bytes()) != plan
        or report["completeness"] != "final"
        or report["registration"] != digest
        or identity["registration"] != digest
        or identity["pin"] != pin
    ):
        raise ValueError("requires final evidence at the exact registration and ready pin")
    rows = coop.verify(directory, plan, identity)
    return dict(pin=pin, registration=digest, **compare(plan, rows))


if __name__ == "__main__":
    print(json.dumps(readback(Path(sys.argv[1]), sys.argv[2]), indent=2))
