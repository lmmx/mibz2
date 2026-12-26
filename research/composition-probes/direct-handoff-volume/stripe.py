#!/usr/bin/env python3
"""Attribute a historical scan imbalance by role, preserving simultaneous counter groups."""

from collections import Counter, defaultdict
import json
from math import isclose, log, prod
from pathlib import Path
from statistics import median

import barrier
import context_time as ctx
import ledger as l

HERE = Path(__file__).resolve().parent
TOTAL = "topdown_total_slots"
TAGS = {
    "core": {"cycles": 0x3C, "instructions": 0xC0, "branches": 0xC4, "branch_misses": 0xC5},
    "td_l1a": {TOTAL: 0x20003C, "topdown_slots_retired": 0x2C2, "topdown_fetch_bubbles": 0x19C},
    "td_l1b": {
        TOTAL: 0x20003C,
        "topdown_slots_issued": 0x10E,
        "topdown_recovery_bubbles": 0x120010D,
    },
}
ROLES = {"main": 1, "worker": 9}
TERMS = ("instructions", "cpi", "ns_per_cycle", "elapsed_per_enabled")


def source():
    """Check the archive, the timed lifetime and the raw event config and scales."""
    ctx.source()
    base = barrier.PIN
    d = l.bundle("stage-counters-i9", "20261219T092746", base)
    assert d["decoder-pin.txt"].decode().strip() == l.V33
    assert l.DATA[l.X][2] in d["corpus.sha256"].decode()
    assert d["decoded-ref.sha256"].split()[0].decode() == l.SHA_OUTPUT
    plan = json.loads(d["pmu_plan.json"])
    assert not plan["hybrid_pmus"] and plan["perf_version"] == "perf version 6.8.12"
    (pmu,) = plan["pmus"]
    assert pmu["name"] == "cpu" and pmu["topdown_mode"] == "sysfs_skl"
    assert len(plan["unavailable"]) == 6 and all(
        m["scope"].startswith("td_l2_") for m in plan["unavailable"]
    )
    config = {}
    for p in plan["passes"]:
        name = p["name"]
        events = p["per_pmu"]["cpu"]
        assert [e["label"] for e in events] == list(TAGS[name])
        assert all(
            e["config"] == TAGS[name][e["label"]] and e["config1"] == 0 and e["type"] == 4
            for e in events
        )
        for e in events:
            any_bit = bool(e["config"] & (1 << 21))
            assert any_bit == (e["label"] in (TOTAL, "topdown_recovery_bubbles"))
            assert e["scale"] == 1 + int(any_bit)
            print("config", name, e["label"], hex(e["config"]), e["scale"], any_bit)
        config[name] = [{k: e[k] for k in ("label", "scale")} for e in events]
    assert tuple(config) == barrier.PASSES
    src = l.blob(base, ctx.H + "stage_counters.rs").decode()
    assert (
        src.index("let data = std::fs::read")
        < src.index("for rep in 0..reps")
        < src.index("let t0 = Instant::now()")
    )
    assert "let out = mibz2::decode_parallel(&data, 10)" in src
    patch = l.blob(base, ctx.H + "patch.py").decode()
    assert (
        "if i == 0 { crate::stage_perf::Role::Main } else { crate::stage_perf::Role::Worker }"
        in patch
    )
    return d, config


def factor(v):
    """Factor the caller-to-mean workplace duration ratio in exact order."""
    i = v["instructions"]
    c = v["cycles"]
    t = v["en"]
    return i, c / i, t / c, v["ns"] / t


def f(nums):
    """Display calculated statistics only after checks."""
    return " ".join(f"{x:.8f}" for x in nums)


def core(a, b):
    """Use the aggregate peer instruction, cycle and clock totals before taking ratios."""
    factors = [x / y for x, y in zip(factor(a), factor(b), strict=True)]
    elapsed = a["ns"] / b["ns"]
    assert isclose(elapsed, prod(factors), rel_tol=1e-12)
    excess = elapsed >= 1.1
    dominant = [
        k for k, r in zip(TERMS, factors, strict=True) if excess and log(r) > 0.5 * log(elapsed)
    ]
    print(
        "core",
        f(
            [
                elapsed,
                *factors,
                a["branches"] / b["branches"],
                a["branch_misses"] / b["branch_misses"],
            ]
        ),
        ",".join(dominant) or "-",
    )
    i, c, hz, wait = factors
    return dict(
        elapsed=elapsed,
        high=excess,
        instr=0.90 <= i <= 1.10,
        cpi=c > 1.2 and "cpi" in dominant,
        clock=0.90 <= hz <= 1.10,
        wait=0.99 <= wait <= 1.01,
    )


def slots(a, b, name):
    """A uses retire and fetch. B uses issue and recovery. No simultaneous A and B."""
    _, item, side = TAGS[name]
    q = 4 if name == "td_l1b" else 1
    unit = a[item] / b[item]
    elapsed = a["ns"] / b["ns"]

    def parts(v):
        total = 4 * v[TOTAL]
        x, y = v[item], q * v[side]
        return total, x, y, total - x - y

    ca, cb = parts(a), parts(b)
    gap = [x - y for x, y in zip(ca, cb, strict=True)]
    assert isclose(gap[0], sum(gap[1:]), abs_tol=1e-6)
    frac = gap[3] / gap[0] if gap[0] > 0 else None
    print(
        "slot",
        f([elapsed, unit, *[x / ca[0] for x in ca[1:]], *[x / cb[0] for x in cb[1:]], *gap]),
        "-" if frac is None else f"{frac:.8f}",
    )
    return dict(
        elapsed=elapsed,
        volume=0.85 <= unit <= 1.15,
        share=ca[1] / ca[0] < cb[1] / cb[0],
        residual=frac is not None and frac >= 0.5,
    )


def compare(row, name, layout, expected):
    """Check both roles separately and reconstruct the whole discovery stage."""
    point = ctx.check(row, name)
    scan = point[0]["scan"]
    assert point[0]["guarded"]["mux"] == 0
    report = row["perf"]
    assert report["pmus"] == [{"name": "cpu", "events": expected}]
    parts = {}
    key = (layout, name, row["rep"])
    total = Counter()
    for role, n in ROLES.items():
        stage = report["roles"][role]["stages"][ctx.M]
        rec = ctx.fields(stage["pmus"], list(TAGS[name]))
        rec["ns"] = stage["ns"]
        rec["calls"] = stage["entries"]
        assert rec["calls"] == rec["w"] == n and not rec["mux"] and rec["en"] == rec["rn"]
        assert all(rec[k] > 0 for k in ("en", "ns", *TAGS[name]))
        total.update(rec)
        parts[role] = {k: x / n for k, x in rec.items()}
        print("raw", *key, role, n, rec["ns"], rec["en"], *(rec[k] for k in TAGS[name]))
    assert total == scan
    a, b = parts.values()
    if key[-1] == 0:
        previous = (HERE / "barrier.txt").read_text().splitlines()
        (cells,) = [line.split() for line in previous if line.startswith(f"{layout} {name} ")]
        assert (cells[3], cells[4]) == (f"{a['ns'] / 1e6:.6f}", f"{b['ns'] / 1e6:.6f}")
    print("relative", *key, end=" ")
    return core(a, b) if name == "core" else slots(a, b, name)


def main():
    """Reconcile all 42 direct calls. Keep all checks on the original lifetimes."""
    data, config = source()
    print("raw layout pass rep role stripes elapsed_ns enabled_ns events_in_config_order")
    print(
        "relative layout pass rep core time I CPI ns_per_cycle elapsed_per_enabled branches misses over_half_log_excess"
    )
    print(
        "relative layout pass rep slot time volume main_part main_side main_residual mean_part mean_side mean_residual gap_total gap_part gap_side gap_residual residual_share_of_positive_gap"
    )
    checks = Counter()
    later = defaultdict(list)
    for layout in l.BUILDS:
        for name in barrier.PASSES:
            rows = l.rows(data, f"stage_counters/{layout}-10t_direct-{name}.jsonl")
            l.check_grid(rows, 7, "rep")
            for row in rows:
                result = compare(row, name, layout, config[name])
                if row["rep"]:
                    later[layout, name].append(result)
                else:
                    for k, ok in result.items():
                        if k not in ("elapsed", "high"):
                            print("condition", layout, name, k, ok)
                            checks["met" if ok else "miss"] += 1
    high = 0
    for (layout, name), values in later.items():
        times = [r["elapsed"] for r in values]
        n = sum(t >= 1.1 for t in times)
        print("later", layout, name, len(times), f([min(times), median(times), max(times)]), n)
        if name == "core":
            high += n
    print("later_substantial_core", high, "of 12", high >= 8)
    checks["met" if high >= 8 else "miss"] += 1
    print("decisions", *checks.items())


if __name__ == "__main__":
    main()
