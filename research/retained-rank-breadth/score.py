"""Score complete, verified cooperative breadth evidence under PERFORMANCE-POLICY §§1-2c."""

import json
import math
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "bench"))
import coop_measure as measure  # noqa: E402
import cooperative as coop  # noqa: E402

PLAN = ROOT / "bench/cooperative/bench-retained-rank-breadth-i9.json"

CORPORA = {
    "wikidata": dict(
        role="primary",
        out_bytes=838_800_784,
        digest="8ce2b0adf3117fb8-0000000000042fc4",
    ),
    "text": dict(
        role="primary",
        out_bytes=63_501_400,
        digest="303ddb958458827e-0000000000002578",
    ),
    "runs": dict(
        role="secondary",
        out_bytes=20_003_552,
        digest="43db58570b9e4c4b-0000000000000798",
    ),
    "pattern": dict(
        role="secondary",
        out_bytes=39_200_000,
        digest="889ac9c7441e2e4d-0000000000001338",
    ),
    "records": dict(
        role="secondary",
        out_bytes=9_600_000,
        digest="d9d1c9f245de0402-0000000000000f88",
    ),
    "random": dict(
        role="secondary",
        out_bytes=8_000_000,
        digest="0abf880d752e9281-0000000000000d9c",
    ),
}

# Two-sided 95% Student-t critical values by degrees of freedom (df = n - 1).
T_CRIT_95 = {
    1: 12.7062,
    2: 4.3027,
    3: 3.1824,
    4: 2.7764,
    5: 2.5706,
    6: 2.4469,
    7: 2.3646,
    8: 2.3060,
    9: 2.2622,
    10: 2.2281,
    11: 2.2010,
    12: 2.1788,
    13: 2.1604,
    14: 2.1448,
    15: 2.1314,
    16: 2.1199,
    17: 2.1098,
    18: 2.1009,
    19: 2.0930,
    20: 2.0860,
    23: 2.0687,
}


def log_ratio_ci(ratios):
    """Return (gmean, lo_95, hi_95) for positive paired ratios."""
    n = len(ratios)
    if n < 2:
        val = ratios[0]
        return val, val, val
    logs = [math.log(x) for x in ratios]
    mean = sum(logs) / n
    var = sum((x - mean) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    tcrit = T_CRIT_95.get(n - 1, 1.96)
    return math.exp(mean), math.exp(mean - tcrit * se), math.exp(mean + tcrit * se)


def arm_summary(rows, out_bytes):
    """Summarize one arm's wall, throughput, CPU, and RSS readings."""
    wall = median(x["wall"] for x in rows)
    return dict(
        wall_ms=wall * 1000.0,
        gb_s=(out_bytes / 1e9) / wall,
        cpu_s=median(x["cpu"] for x in rows),
        rss_median_kib=median(x["rss_kb"] for x in rows),
        rss_peak_kib=max(x["rss_kb"] for x in rows),
    )


def score_cell(ctrl, rank, out_bytes):
    """Score one paired (build, corpus, threads) cell."""
    if not ctrl or [x["round"] for x in ctrl] != [x["round"] for x in rank]:
        raise ValueError("unpaired arms")
    ratios = [r["wall"] / c["wall"] for r, c in zip(rank, ctrl)]
    gmean, lo, hi = log_ratio_ci(ratios)
    c_sum = arm_summary(ctrl, out_bytes)
    r_sum = arm_summary(rank, out_bytes)
    rss_ratio = r_sum["rss_peak_kib"] / c_sum["rss_peak_kib"]
    rss_delta_mib = (r_sum["rss_peak_kib"] - c_sum["rss_peak_kib"]) / 1024.0
    cpu_pairs = [r["cpu"] / c["cpu"] for r, c in zip(rank, ctrl) if c["cpu"] > 0 and r["cpu"] > 0]
    cpu_ratio = median(cpu_pairs) if cpu_pairs else None
    return dict(
        control=c_sum,
        candidate=r_sum,
        pairs=len(ratios),
        wins=sum(x < 1.0 for x in ratios),
        wall_ratio_median=median(ratios),
        wall_ratio_gmean=gmean,
        ci95=[lo, hi],
        wall_sum_ratio=sum(s["wall"] for s in rank) / sum(s["wall"] for s in ctrl),
        cpu_ratio=cpu_ratio,
        rss_peak_ratio=rss_ratio,
        rss_delta_mib=rss_delta_mib,
        ratios=ratios,
    )


def evaluate_build(cells):
    """Evaluate PERFORMANCE-POLICY §§1-2c rules 1-4 on one build."""
    reasons = []
    primary_cells = [(k, c) for k, c in cells.items() if CORPORA[k[0]]["role"] == "primary"]
    secondary_cells = [(k, c) for k, c in cells.items() if CORPORA[k[0]]["role"] == "secondary"]

    # Best established primary gain (CI upper bound < 1.00) and Wikidata 10T check.
    primary_gains = [1.0 - c["wall_ratio_gmean"] for _, c in primary_cells if c["ci95"][1] < 1.0]
    best_primary_gain = max(primary_gains) if primary_gains else 0.0
    if not primary_gains:
        reasons.append("rule 1: no primary wall gain beyond noise")

    wd10 = cells.get(("wikidata", 10))
    if wd10 is None or wd10["wall_ratio_median"] >= 1.0 or wd10["ci95"][1] >= 1.0:
        reasons.append("rule 1: wikidata 10T did not improve beyond noise")

    # Rule 2: no primary regression beyond noise (delegated <=2% text envelope if Wikidata >=2x).
    wd_gains = [
        1.0 - c["wall_ratio_gmean"]
        for (corpus, _), c in primary_cells
        if corpus == "wikidata" and c["ci95"][1] < 1.0
    ]
    max_wd_gain = max(wd_gains) if wd_gains else 0.0
    for (corpus, threads), c in primary_cells:
        if c["ci95"][0] > 1.0:
            loss = c["wall_ratio_gmean"] - 1.0
            if corpus == "wikidata":
                reasons.append(
                    f"rule 2: primary wikidata/{threads}T regression "
                    f"{c['wall_ratio_gmean']:.4f}x {c['ci95']}"
                )
            elif loss > 0.02 or max_wd_gain < 2.0 * loss:
                reasons.append(
                    f"rule 2: primary {corpus}/{threads}T regression "
                    f"{c['wall_ratio_gmean']:.4f}x outside delegated envelope"
                )

    # Rule 3: bounded secondary guards (<= +5%, or <= +10% if <= 0.5x primary gain).
    for (corpus, threads), c in secondary_cells:
        if c["ci95"][0] > 1.0:
            loss = c["wall_ratio_gmean"] - 1.0
            if loss > 0.10:
                reasons.append(
                    f"rule 3: secondary {corpus}/{threads}T regression > +10%: "
                    f"{c['wall_ratio_gmean']:.4f}x"
                )
            elif loss > 0.05 and best_primary_gain < 2.0 * loss:
                reasons.append(
                    f"rule 3: secondary {corpus}/{threads}T regression +{loss * 100:.1f}% "
                    f"exceeds 5% without >=2x primary gain"
                )

    # Rule 4: peak RSS > +10% requires >= 5% primary wall gain beyond noise and <= 64 MiB growth.
    substantial_gain = any(c["ci95"][1] <= 0.95 for _, c in primary_cells)
    for (corpus, threads), c in cells.items():
        if c["rss_peak_ratio"] > 1.10:
            if not substantial_gain or c["rss_delta_mib"] > 64.0:
                reasons.append(
                    f"rule 4: RSS {c['rss_peak_ratio']:.4f}x ({c['rss_delta_mib']:+.2f} MiB) "
                    f"on {corpus}/{threads}T without accepted-by-rule >=5% gain & <=64 MiB"
                )

    return dict(passed=not reasons, reasons=reasons)


def compare(plan, batches):
    """Verify the full cooperative grid and score every cell and build."""
    samples = measure.verify_grid(plan, batches)
    for s in samples:
        corpus = Path(s["file"]).stem
        spec = CORPORA.get(corpus)
        if spec is None:
            raise ValueError(f"unregistered corpus in sample: {corpus}")
        if s["hash"] != spec["digest"] or not isinstance(s["rss_kb"], int) or s["rss_kb"] <= 0:
            raise ValueError(f"unexpected output identity or memory reading on {corpus}")

    builds = {}
    for build, suffix in (("default", ""), ("jcc32", "32")):
        cells = {}
        for corpus in CORPORA:
            for threads in plan["measure"]["threads"]:
                ctrl = [
                    s
                    for s in samples
                    if Path(s["file"]).stem == corpus
                    and s["threads"] == threads
                    and s["arm"].split("@")[0] == "base" + suffix
                ]
                rank = [
                    s
                    for s in samples
                    if Path(s["file"]).stem == corpus
                    and s["threads"] == threads
                    and s["arm"].split("@")[0] == "rank" + suffix
                ]
                cells[(corpus, threads)] = score_cell(ctrl, rank, CORPORA[corpus]["out_bytes"])
        policy = evaluate_build(cells)
        builds[build] = dict(
            policy=policy,
            cells={f"{c}/{t}T": v for (c, t), v in cells.items()},
        )

    promote = builds["default"]["policy"]["passed"] and builds["jcc32"]["policy"]["passed"]
    return dict(verdict="PROMOTE" if promote else "HOLD", builds=builds)


def readback(directory, pin):
    """Verify final cooperative bundle identity, registration, and grid, then score."""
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
