#!/usr/bin/env python3
"""Price counter reads on their own roles. Test against earlier uninstrumented processes."""

from collections import Counter, defaultdict
from fractions import Fraction
from itertools import product
import json
from statistics import mean

import barrier
import context_time as ctx
import ledger
import roles
import stripe

CPU = ("cpu-cycles", "instructions", "branch-instructions", "branch-misses")
KEYS = ("en", *stripe.TAGS["core"])


def emit(*args):
    """Avoid float arithmetic on the price, discrepancies or the individual comparisons."""
    print(*(f"{float(x):.7f}" if isinstance(x, Fraction) else x for x in args))


def decision(label, ok, *values):
    """Keep failed predictions in the same output as passing ones."""
    emit("decision", label, "met" if ok else "miss", *values)


def ordered(text, *markers):
    """Require these phrases in this order in the archive, allowing other code between."""
    at = 0
    for m in markers:
        at = text.index(m, at) + len(m)


def sources():
    """Check the process scope, disposition and counters at the exact recorded recipe."""
    roles.source()
    data, config = stripe.source()
    root = ctx.H.removesuffix("harness/")
    recipe = ledger.blob(barrier.PIN, root + "run.sh").decode()
    ordered(
        recipe,
        "--verify-first",
        "for m in read_only",
        "perf stat -x,",
        "--mode read_only",
        "perf stat -x,",
        '--mode "$m"',
        "--expect-bytes",
    )
    assert "--verify-sha" not in recipe[recipe.index("for m in read_only") :]
    ordered(
        ledger.blob(barrier.PIN, ctx.H + "stage_whole.rs").decode(),
        "let mut verify_sha = false;",
        "let data = std::fs::read",
        "let t0 = Instant::now();",
        '"read_only" =>',
        "mibz2::decode(&data)",
        "if verify_sha",
        "(n, sha)",
        "mibz2::decode_parallel(&data, 10)",
        "if verify_sha",
        "(n, sha)",
        "run_stream_10t(&data, verify_sha)",
        "let wall_s = t0.elapsed()",
    )
    ordered(
        ledger.blob(barrier.PIN, ctx.H + "stage_perf.rs").decode(),
        "let t0 = Instant::now();",
        "let s0 = st.read_all();",
        "for _ in 0..64",
        "last = st.read_all();",
        "let dt = t0.elapsed()",
        "st.empty_reads = 64;",
        ".add(&s0[pi], &last[pi]",
        "st.prev_snaps = last;",
    )
    plan = json.loads(data["pmu_plan.json"])
    events = next(p for p in plan["passes"] if p["name"] == "core")["per_pmu"]["cpu"]
    assert [ev["perf_event"] for ev in events] == [f"cpu/{tag}/" for tag in CPU]
    return data, config


def whole(data, layout, mode):
    """Read all seven fresh processes, recording the printed run time at full coverage."""
    signals = []
    for i in range(7):
        base = f"perf_stat/{layout}-{mode}-core-r{i}"
        run = json.loads(data[base + ".json"])
        assert run["mode"] == mode and run["sha256"] is None
        assert run["in_bytes"] == ledger.DATA[ledger.X][0]
        assert run["out_bytes"] == (0 if mode == "read_only" else ledger.DATA[ledger.X][1])
        assert run["wall_s"] >= 0
        text = data[base + ".csv"].decode()
        lines = [s for s in text.splitlines() if s and not s.startswith("#")]
        counts = Counter()
        times = set()
        for line, tag, key in zip(lines, CPU, KEYS[1:], strict=True):
            n, unit, event, t, pct, *rest = line.split(",")
            assert unit == "" and event == f"cpu/{tag}/" and pct == "100.00" and not any(rest)
            counts[key] = int(n)
            assert counts[key] > 0 and int(t) > 0
            times.add(int(t))
        (counts["en"],) = times
        signals.append(counts)
    return signals


def priced(row, mode, name, config):
    """Every window uses its own role's empty mean, with one more root read per guard."""
    seen, members = roles.record(mode, row, name)
    report = row["perf"]
    assert report["pmus"] == [{"name": "cpu", "events": config[name]}]
    groups = defaultdict(Counter)
    labels = list(stripe.TAGS[name])
    for role, detail in report["roles"].items():
        cal = ctx.fields(detail["empty_pmus"], labels)
        n = detail["empty_reads"]
        assert n == 64 * roles.ROLES[mode][role] and cal["mux"] == 0 and cal["rn"] == cal["en"]
        total = Counter()
        for tag, s in detail["stages"].items():
            key = {ctx.O: "O", ctx.M: "M"}.get(tag, "B")
            rec = ctx.fields(s["pmus"], labels)
            assert rec["mux"] == 0 and rec["rn"] == rec["en"]
            for k in ("en", *labels):
                rec["cost", k] = Fraction(cal[k] * rec["w"], n)
            groups[role, key].update(rec)
            groups["all", key].update(rec)
            total.update(rec)
        assert (total["w"], total["en"]) == (members[role]["w"], members[role]["en"])
        groups["all", "total"].update(total)
        groups["all", "cal"].update(cal)
    assert groups["all", "total"]["en"] == seen["en"]
    return groups


def stamped(data, layout, mode, name, config):
    """Seven readings from a single process with one initial retained result."""
    rows = ledger.rows(data, f"stage_counters/{layout}-{mode}-{name}.jsonl")
    assert [r["rep"] for r in rows] == list(range(7))
    return [priced(r, mode, name, config) for r in rows]


def average(seq):
    """Preserve exact rational values through every decision."""
    return mean(Fraction(x) for x in seq)


def first(prices, layout):
    """Aggregate role sums over the three passes without mixing their PMU events."""
    print(
        "first layout role group mean_windows mean_ns price_ns fraction residual_ns twice_residual_ns"
    )
    pooled = {}
    for key in (("all", "M"), ("all", "B"), ("all", "O"), ("main", "O"), ("worker", "O")):
        refs = [p[key] for p in prices]
        w, act, cost = (average(r[t] for r in refs) for t in ("w", "en", ("cost", "en")))
        emit("first", layout, *key, w, act, cost, cost / act, act - cost, act - 2 * cost)
        pooled[key] = (act, cost)
    scan, block, other, caller, peers = pooled.values()
    assert all(x + y == z for x, y, z in zip(caller, peers, other, strict=True))
    cal = average(p["all", "cal"]["en"] for p in prices)
    gap = scan[1] + other[1] + cal
    emit("gap", layout, "calibration_ns", cal, "equivalent_ms", gap / 10000000)
    decision("other", other[0] <= 10 * other[1] and 4 * other[1] <= other[0], other[1] / other[0])
    decision("caller", 10 * caller[1] < caller[0], caller[1] / caller[0])
    decision("helpers", 20 * peers[1] > 3 * peers[0], peers[1] / peers[0])
    decision("magic", 1000 * scan[1] < scan[0], scan[1] / scan[0])
    decision("twice", other[0] - 2 * other[1] > 10000000, other[0] - 2 * other[1])
    decision("b_over_o", block[1] > 3 * other[1], block[1] / other[1])
    decision("gap", gap < 7000000, gap / 10000000)


def change(rows, layout):
    """Keep the first caller's part of O and test attribution on the later increments."""
    print("other layout role key first price residual twice later price residual twice increase")
    for key in KEYS:
        bumps = []
        for role in ("all", "main", "worker"):
            sample = [r[role, "O"] for r in rows]
            vals = []
            for cases in (sample[:1], sample[1:]):
                b = average(v[key] for v in cases)
                cost = average(v["cost", key] for v in cases)
                vals.extend((b, cost, b - cost, b - 2 * cost))
            bumps.append(vals[4] - vals[0])
            emit("other", layout, role, key, *vals, bumps[-1])
        assert bumps[1] + bumps[2] == bumps[0]
        if bumps[0] == 0:
            emit("share", layout, key, "undefined")
        else:
            emit("share", layout, key, bumps[1] / bumps[0])
        if key in ("en", "instructions"):
            decision(
                "caller_change_" + key, bumps[0] > 0 and 20 * bumps[1] >= 17 * bumps[0], *bumps
            )


def control(rows, whole_rows, background, mode, layout):
    """Compare like result dispositions. Report all sensitivity cases without pairing trials."""
    print(
        "check layout mode key whole background reference guarded charge err err1 err2 price_ratio improved n"
    )
    for key in KEYS:
        pairs = [(v["all", "total"][key], v["all", "total"]["cost", key]) for v in rows[1:]]
        bare = [v[key] for v in whole_rows]
        inp = [v[key] for v in background]
        assert min(bare) > max(inp) and len(bare) == len(inp) == 7 and len(pairs) == 6
        ext = average(bare) - average(inp)
        got = average(g for g, c in pairs)
        estimate = average(c for g, c in pairs)
        assert estimate > 0
        errs = [(got - i * estimate - ext) / ext for i in range(3)]
        factor = (got - ext) / estimate
        improve = sum(
            abs(g - c - x + y) < abs(g - x + y) for (g, c), x, y in product(pairs, bare, inp)
        )
        n = len(pairs) * len(bare) * len(inp)
        emit(
            "check",
            layout,
            mode,
            key,
            average(bare),
            average(inp),
            ext,
            got,
            estimate,
            *errs,
            factor,
            improve,
            n,
        )
        if mode == roles.DIRECT and key in ("cycles", "instructions"):
            decision("agreement_" + key, 20 * abs(errs[0]) < 1, errs[0])
            if key == "instructions":
                decision("closer", abs(errs[1]) < abs(errs[0]), *errs[:2])
            decision(
                "sensitivity_" + key, (4 * improve > 3 * n) == (key == "instructions"), improve, n
            )


def main():
    """Core contrasts for all drivers and first-call clock estimates for the direct driver."""
    data, config = sources()
    for layout in ledger.BUILDS:
        background = whole(data, layout, "read_only")
        for mode in roles.ROLES:
            rows = stamped(data, layout, mode, "core", config)
            ext = whole(data, layout, mode)
            if mode == roles.DIRECT:
                more = [stamped(data, layout, mode, name, config)[0] for name in barrier.PASSES[1:]]
                first([rows[0], *more], layout)
                change(rows, layout)
            control(rows, ext, background, mode, layout)


if __name__ == "__main__":
    assert __debug__
    main()
