#!/usr/bin/env python3
"""Reconcile elapsed and perf task-context clocks on the archived direct route."""

from collections import Counter
from statistics import mean
import math

import barrier
import ledger

H = "research/explorations/stage-counters-i9/harness/"
M, O = "magic_scan", "other_overhead"
ROLES = dict(main=1, worker=18)


def source():
    """Check the moving boundary, group clocks and stage-stack discipline at the actual pin."""
    code = ledger.blob(barrier.PIN, H + "stage_perf.rs").decode()
    lines = [
        "const READ_FORMAT: u64 = 1 | 2 | 8;",
        "attr[4] = READ_FORMAT;",
        "attr[5] = if group < 0 { 1 } else { 0 } | (1 << 6);",
        "attr.as_ptr(),\n            0i64,\n            -1i64,",
        "enabled: buf[1]",
        "running: buf[2]",
        "let e = b.enabled.wrapping_sub(a.enabled);",
        "let r = b.running.wrapping_sub(a.running);",
        "self.enabled = self.enabled.saturating_add(e);",
        "self.running = self.running.saturating_add(r);",
        "self.windows = self.windows.saturating_add(1);",
        "g.ctl(IOC_ENABLE)",
        "stack: vec![Stage::Other]",
        "st.prev_snaps = last;",
        "st.prev_t = Instant::now();",
        "fn credit_current",
        "let now_snaps = self.read_all();",
        "let now_t = Instant::now();",
        ".saturating_duration_since(self.prev_t)",
        "acc.pmus[pi].add(&self.prev_snaps[pi], &now_snaps[pi], n_ev);",
        "self.prev_snaps = now_snaps;",
        "self.prev_t = now_t;",
        "fn push(&mut self, stage: Stage)",
        "self.credit_current();",
        "self.stack.push(stage);",
        "fn pop(&mut self)",
        "self.credit_current();",
        "self.stack.pop();",
        "fn finish(mut self)",
        "self.credit_current();",
        "g.ctl(IOC_DISABLE)",
    ]
    cursor = 0
    for line in lines:
        cursor = code.index(line, cursor) + len(line)
    assert code.count("self.credit_current();") == 3
    patch = ledger.blob(barrier.PIN, H + "patch.py").decode()
    assert "Stage::Other" not in patch and patch.count("Stage::MagicScan") == 1
    print("source task group, clock order, stack and single scan site checked")


def fields(bucket, labels):
    """Keep enabled and running readings separate, even on multiplexed windows."""
    assert set(bucket) == {"cpu"}
    b = bucket["cpu"]
    assert len(b["v"]) == len(labels)
    assert 0 <= b["rn"] <= b["en"] and 0 <= b["mux"] <= b["w"]
    assert b["mux"] or b["rn"] == b["en"]
    assert b["w"] or b["en"] == 0
    c = Counter({k: b[k] for k in ("en", "rn", "w", "mux")})
    c.update(dict(zip(labels, b["v"], strict=True)))
    return c


def measure(role, group, labels):
    """One role, with one calibrated root window per guard and two per nested stage."""
    guards = ROLES[role]
    assert group["threads"] == guards and group["empty_reads"] == 64 * guards
    empty = fields(group["empty_pmus"], labels)
    assert empty["w"] == guards and empty["en"] > 0
    empty["ns"] = group["empty_ns"]
    totals = {"block": Counter(), "scan": Counter(), "other": Counter()}
    signs = {}
    for stage, sample in group["stages"].items():
        row = fields(sample["pmus"], labels)
        row["ns"] = sample["ns"]
        row["calls"] = sample["entries"]
        assert sum(sample["core_type_ns"].values()) == row["ns"]
        assert row["w"] >= row["calls"]
        totals[{M: "scan", O: "other"}.get(stage, "block")].update(row)
        signs[stage] = row["ns"] - row["en"]
    assert totals["other"]["calls"] == 0
    assert totals["scan"]["calls"] == totals["scan"]["w"] == (1 if role == "main" else 9)
    root = totals["other"] + totals["scan"]
    all_stages = root + totals["block"]
    assert all_stages["w"] == 2 * all_stages["calls"] + guards
    totals.update(guarded=all_stages, nonblock=root, calibration=empty)
    return totals, signs


def delta(counter):
    """All differences are signed and in original ns until the report."""
    return counter["ns"] - counter["en"]


def check(row, name):
    """Close the elapsed, enabled and unbracketed partitions without fitting a scale."""
    perf = row["perf"]
    assert row["mode"] == "10t_direct"
    assert (row["in_bytes"], row["out_bytes"]) == ledger.DATA[ledger.X][:2]
    assert row["sha256"] == (None if row["rep"] else ledger.SHA_OUTPUT)
    assert perf["pass"] == name and not perf["errors"] and perf["roles"].keys() == ROLES.keys()
    (pmu,) = perf["pmus"]
    assert pmu["name"] == "cpu"
    labels = [e["label"] for e in pmu["events"]]
    assert len(set(labels)) == len(labels)
    if name == "core":
        assert labels[0] == "cycles" and pmu["events"][0]["scale"] == 1
    roles = {}
    signs = Counter()
    for role in ROLES:
        roles[role], splits = measure(role, perf["roles"][role], labels)
        signs.update(splits)
    sums = {k: roles["main"][k] + roles["worker"][k] for k in roles["main"]}
    root = sums["guarded"]
    assert sum(signs.values()) == delta(root)
    cap = round(row["wall_s"] * 1e9) * 10
    x = cap - root["ns"]
    gap = cap - sums["block"]["ns"]
    o = sums["nonblock"]
    assert gap == o["en"] + delta(o) + x
    assert cap == root["en"] + delta(root) + x and x >= sums["calibration"]["ns"]
    if row["rep"] == 0:
        old = barrier.check(row, name)
        for a, b in (
            (sums["scan"]["ns"], old["scan_price"]),
            (sums["other"]["ns"], old["other"]),
            (x - sums["calibration"]["ns"], old["uncovered"]),
            (gap, old["gap"]),
        ):
            assert math.isclose(a / 1e7, b, abs_tol=1e-8)
    # Each root window except the last ends in a top-level push.
    # Only magic is a non-block push. Coalesce all adjacent block windows.
    k = sums["other"]["w"] - sums["scan"]["calls"]
    spans = {
        "guarded": 19,
        "block": k - 19,
        "nonblock": k,
        "scan": sums["scan"]["w"],
        "other": sums["other"]["w"],
    }
    assert all(0 < m <= sums[t]["w"] for t, m in spans.items())
    main = delta(roles["main"]["other"])
    worker = delta(roles["worker"]["other"])
    assert main + worker == delta(sums["other"])
    return sums, spans, signs, dict(cap=cap, gap=gap, x=x, main=main, worker=worker)


def assess(first, later, layout):
    """Report means on like-for-like rows and stress the alignment of both clocks."""
    for label, data in (("first", first), ("later", later)):
        n = len(data)
        assert n == (3 if label == "first" else 18)
        key = layout, label
        cap, gap, x, caller, other = (
            mean(d[k] for _, _, _, d in data) for k in ("cap", "gap", "x", "main", "worker")
        )
        print("totals", *key, n, *(f"{a / 1e6:.6f}" for a in (cap, gap, x, caller, other)))
        for tag in ("block", "scan", "other", "nonblock", "guarded", "calibration"):
            cells = [s[tag] for s, _, _, _ in data]
            a, b, c = (mean(r[k] for r in cells) for k in ("ns", "en", "rn"))
            m = mean(r["w"] for r in cells)
            deficit = a - b
            print(
                "ledger",
                *key,
                tag,
                *(f"{v / 1e6:.6f}" for v in (a, b, c, deficit)),
                f"{b / a:.6f}",
                f"{m:.2f}",
            )
            if tag == "calibration":
                continue
            segments = mean(w[tag] for _, w, _, _ in data)
            tolerance = 0.0001 * a
            swing = (abs(deficit) - tolerance) / segments
            print(
                "sensitivity",
                *key,
                tag,
                f"{segments:.2f}",
                f"{swing:.2f}",
                *(
                    f"{(deficit + sign * (segments * width + tolerance)) / 1e6:.6f}"
                    for width in (100, 1000)
                    for sign in (-1, 1)
                ),
            )
            if label == "first":
                if tag in ("block", "scan", "other"):
                    print(
                        "check",
                        layout,
                        tag,
                        b / a >= {"block": 0.97, "scan": 0.95, "other": 0.70}[tag],
                    )
                if tag == "nonblock":
                    print("check", layout, "combined_delta_under_one_per_place", deficit < 1e7)
        if label == "first":
            print("check", layout, "other_delta_worker_larger", other > caller)
        for name in data[0][2]:
            residuals = [part[name] for _, _, part, _ in data]
            print(
                "residual",
                *key,
                name,
                sum(x < 0 for x in residuals),
                *(f"{f(residuals) / 1e6:.6f}" for f in (min, mean, max)),
            )


def main():
    """Recheck all 42 direct calls including the six kept-output observations."""
    source()
    d = ledger.bundle("stage-counters-i9", "20261219T092746", barrier.PIN)
    assert d["decoder-pin.txt"].decode().strip() == ledger.V33
    assert ledger.DATA[ledger.X][2] in d["corpus.sha256"].decode()
    assert d["decoded-ref.sha256"].split()[0].decode() == ledger.SHA_OUTPUT
    assert d["perf_version.txt"].decode().strip() == "perf version 6.8.12"
    print("Each time in worker-ms except switch_ns. Deltas are elapsed minus enabled.")
    print(
        "call layout pass rep B_delta scan_delta other_delta all_delta mux rn/en cycles/en mux_ok rate_ok"
    )
    print("totals layout lifetime n capacity gap X other_main_delta other_workers_delta")
    print("ledger layout lifetime group elapsed en rn delta en/elapsed windows")
    print("sensitivity layout lifetime group segments switch_ns lo100 hi100 lo1000 hi1000")
    print("residual layout lifetime stage negative_calls min mean max")
    for layout in ledger.BUILDS:
        first, later = [], []
        for name in barrier.PASSES:
            cells = ledger.rows(d, f"stage_counters/{layout}-10t_direct-{name}.jsonl")
            ledger.check_grid(cells, 7, "rep")
            for row in cells:
                point = check(row, name)
                (first if row["rep"] == 0 else later).append(point)
                s = point[0]
                total = s["guarded"]
                rate = total["cycles"] / total["en"] if name == "core" else None
                fraction = total["rn"] / total["en"]
                print(
                    "call",
                    layout,
                    name,
                    row["rep"],
                    *(f"{delta(s[k]) / 1e6:.6f}" for k in ("block", "scan", "other", "guarded")),
                    total["mux"],
                    f"{fraction:.9f}",
                    "-" if rate is None else f"{rate:.6f}",
                    fraction >= 0.999,
                    "-" if rate is None else 4.4 <= rate <= 5.2,
                )
        assess(first, later, layout)


if __name__ == "__main__":
    main()
