"""Conditional resolution budgets. All CPU amounts are active ms x4."""

import csv
import json
from pathlib import Path

here = Path(__file__).resolve().parent
flat = here.parent / "flat-pair-price"
leaps = here.parents[1] / "explorations/big-leaps-2026-12-20/results"


def read(path):
    """Read archived inputs."""
    return json.loads(path.read_text())


def records(path):
    """Read keyed TSV records."""
    with path.open() as stream:
        yield from csv.DictReader(stream, delimiter="\t")


counts = {
    (r.pop("arm"), r.pop("scope")): {k: int(v) for k, v in r.items()}
    for r in records(here / "counts.tsv")
}
verified = {r["arm"]: r for r in records(flat / "results/verified.tsv")}
ratios = {
    (r["build"], r["arm"]): float(r["median_ratio"])
    for r in records(flat / "results/comparisons.tsv")
    if r["vs"] == "D1_bm8"
}
prior = read(flat / "forecast.json")
prices = read(flat / "results/prices.json")
original = read(leaps / "round3-pre-reg-pricing.json")
old = {r["id"]: r["paid_dcpu_x4"] for r in original["entries"]}
old.update(
    {
        r["id"]: r["dcpu_x4"]
        for r in read(leaps / "round4-redesigns-and-compositions.json")["round4_redesigns"]
    }
)
stages = {r["stage"]: r["cur_ms_x4"] for r in read(leaps / "round1-budget.json")["stage_table"]}
k = original["kappa"]
keep = 1 - original["alpha"]
u = 4e-6
probe = 1.0
issue = 4.0
table = []
roots = []


def record(arm, delta, resolution, calls, avoid, issue_count, shared_avoid, multi=True):
    """Solve the 3% inequality for the replaceable part of the bill."""

    # Original price already contains resolution. Only replace that part.
    def wall(d):
        return parent + k * d * (keep if multi and d < 0 else 1)

    fixed = delta - resolution
    need = delta + 0.03 * parent / (k * (keep if multi else 1))
    budget = resolution - need
    memo = resolution - avoid + u * probe * calls
    shared = memo - shared_avoid + u * issue * issue_count
    assert min(memo, shared, resolution - avoid - shared_avoid) >= -1e-8
    table.append(
        [
            context,
            build,
            arm,
            parent,
            0.97 * parent,
            wall(delta),
            delta,
            need,
            resolution,
            budget,
            calls,
            budget / (u * calls) if calls else "-",
            avoid,
            memo,
            wall(fixed + memo),
            wall(delta - avoid),
            wall(delta - avoid - shared_avoid),
            shared,
            wall(fixed + shared),
            wall(fixed),
        ]
    )


def long_arm(arm, delta):
    """Estimate the cost of long lookup and DAG traversal."""
    a = counts[arm, "all"]
    # Allocate the staged seal by the VM 1T marginal coefficients.
    # The P/H bottom assignment copy is paid once already, outside the code lookup.
    unit = seal * 39.6 / (20 * 827858 + 39.6 * a["n"])
    resolve = unit * a["n"] + 12 * u * sum(a["units_" + i] for i in "abc")

    def benefit(bucket):
        return unit * a[bucket] + 12 * u * a["units_" + bucket]

    record(arm, delta, resolve, a["n"], benefit("a"), a["issues"], benefit("shared"), False)
    if arm[0] not in "PHN":
        return
    # Also solve for just the deferred subset. Allow the entire bottom
    # copy bill in the cap, but code reuse does not avoid these copies.
    copy = u * 7 * int(verified[arm]["seal_copies"]) if arm[0] in "PH" else 0
    for label in (arm, arm + "-fields"):
        a = counts[label, "deferred"]
        n = a["n"]
        deferred = unit * n + 12 * u * sum(a["units_" + i] for i in "abc") + copy
        needed = table[-1][7]
        credit = benefit("a")
        memo = deferred - credit + u * probe * n
        roots.append(
            [
                context,
                build,
                label,
                n,
                copy,
                deferred,
                deferred - needed,
                (deferred - needed) / (u * n),
                needed / (u * a["a"]),
                credit,
                memo,
                parent + k * (delta + memo - deferred),
            ]
        )
        assert roots[-1][-1] > 0.97 * parent


for build, j in [("default", 0), ("jcc32", 1)]:
    proxy = prior[build]["stage_proxy_cpu_ms_x4"]
    for context in ("retained", "atlas", "source"):
        atlas = context == "atlas"
        source = context == "source"
        parent = (
            original["base_wall_ms"]
            if source
            else [97.57, 98.66][j]
            if atlas
            else prices[build]["parent_ms"]
        )
        seal = stages["elim_seal"] if source else proxy["elim_seal"]
        elim = stages["elimination"] if source else proxy["elimination"]
        if atlas:
            elim -= [8.14, 7.31][j]
            seal -= [4.06, 3.14][j]
        if not source:
            long_arm("D1" if atlas else "flat", 0)
            for name, r in prices[build]["arms"].items():
                if name[0] not in "PHN":
                    continue
                arm = name.split("_")[0]
                delta = r["delta_ms"] / k
                if atlas:
                    # Fixed constructor (including D9) and fused wire.
                    # Transport the paired differential on the D1 control.
                    span = (
                        prices[build]["proxy_cpu_span_ms_x4"]
                        * prices[build]["arms"]["D1_bm8"]["paired_ratio"]
                    )
                    delta = span * (ratios[build, name] - 1)
                long_arm(arm, delta)
            if atlas:
                for arm, raw in [("N1", [23.69, 17.49]), ("N2", [50.85, 33.49])]:
                    long_arm(arm, raw[j])
                    table[-1][2] += "-round5"
                    for row in roots[-2:]:
                        row[2] += "-round5"
        if source and j:
            continue
        chase = stages["chase_or_walk"] if source else 118.20
        for arm in ("quote", "top1", "top4", "top16"):
            a = counts[arm, "all"]
            m = a["issues"]
            travel = u * a["n"] * (1.39 if arm == "top16" else 1.33) - chase
            for variant in ("paid", "min"):
                # Both terms in these dictionaries are per DISTINCT word/token.
                # No second deduction for inline repeats or alias hits.
                if variant == "paid":
                    r = u * 65 * a["c"]
                    cost = travel + u * m * (2.50 + 0.52) + r
                else:
                    r = u * 0.15 * a["c_B"] / 2
                    cost = travel + u * m * (1.50 + 0.25) + r
                record(arm + "-" + variant, cost, r, a["n"], 0, m, 0)
        for arm in ("L08", "L08-R", "L12", "L12-R", "L13", "L13-R"):
            delta = old[arm]
            if arm.startswith("L08"):
                delta += (stages["elimination"] - elim) * (0.35 if arm == "L08" else 0.10)
            if arm.startswith("L12") and not source:
                # Round 4 curvature for half the original cut, scaled by
                # remaining worker consumer bill.
                ratio = (31.26 + chase + 0.55 * 151.78) / (
                    stages["wiring"] + stages["chase_or_walk"] + 0.55 * stages["spelling"]
                )
                delta += (1 - ratio) * (67.42 if arm == "L12" else 35.80)
            if arm.startswith(("L08", "L12")):
                record(arm, delta, 0, 0, 0, 0, 0)
                continue
            hybrid = arm == "L13-R"
            delta += (stages["elimination"] - elim) * (0.12 if hybrid else 0.35)
            delta += (stages["elim_seal"] - seal) * (0.50 if hybrid else 1)
            a = counts["flat" if hybrid else "L13", "all"]
            r = 12 * u * (120000 if hybrid else 327998)

            def dfs(bucket):
                """Return traversal credit for roots in this bucket."""
                return r * a[bucket] / a["n"] if hybrid else 12 * u * a["units_" + bucket]

            record(arm, delta, r, a["n"], dfs("a"), a["issues"], dfs("shared"))

with (here / "prices.tsv").open("w") as f:
    print(
        "parent build arm base gate before delta_cpu needed_cpu R cap calls cap_ns hit_credit memo_R memo_wall free_hits free_shared shared_R shared_wall zero_R".replace(
            " ", "\t"
        ),
        file=f,
    )
    for row in table:
        print(*(f"{x:.6f}" if isinstance(x, float) else x for x in row), sep="\t", file=f)
        assert min(row[14:17] + [row[18]]) > row[4], row


with (here / "roots.tsv").open("w") as f:
    print(
        "parent build arm n bottom R cap cap_ns needed_ns_per_hit hit_credit memo_R memo_wall".replace(
            " ", "\t"
        ),
        file=f,
    )
    for row in roots:
        print(*(f"{x:.6f}" if isinstance(x, float) else x for x in row), sep="\t", file=f)
