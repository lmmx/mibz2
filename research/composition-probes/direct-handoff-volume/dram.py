#!/usr/bin/env python3
"""A conditional bandwidth budget, preserving the archive's per-sample clocks."""

from collections import defaultdict
from dataclasses import dataclass
import hashlib
import itertools
import json
import math
from pathlib import Path
import subprocess as sp
import sys
from statistics import median
import tempfile

import dispatch
import ledger as l
from stage import ROOT

BASE = "4ec4a8a9d54f55b70a46588425b4cca259a730f9"
R = Path("research/explorations/contended-first-touch")
FT = ROOT / R
sys.path.insert(0, str(FT))
import score as old

N = l.DATA[l.X][1]
TARGET = N / 10e9  # seconds per call for 10 decimal GB/s
INPUT = "counts.jsonl"
BIN = "d355f38e172455dd7695bd6e4d952c38ae1d93136c7f7d07ba3bbae91fe8cb87"
EVENTS = ("uncore_imc/data_reads/", "uncore_imc/data_writes/")
SWEEP = [1, 2, 4, 6, 8, 10]
COUNT = [1, 4, 10]
GROUPS = ["priv", "rfo", "llc", "tlb", "stall"]
IN_SITU = [dict(kind="insitu", threads=10, cores=0), dict(kind="insitu", threads=8, cores=8)]


def sources():
    assert Path(old.__file__).resolve() == FT / "score.py"
    for p in ("ft_run.py", "ft_probe.rs", "run.sh", "score.py"):
        origin = l.blob(BASE, str(R / p))
        if p == "score.py":
            before = b'return rs[0]["map_pages"] if rs else None'
            assert origin.count(before) == 1
            origin = origin.replace(before, b'return rs[0].get("map_pages") if rs else None')
        assert origin == (FT / p).read_bytes()
    s = (FT / "run.sh").read_text()
    assert "PIN=" + l.V35 in s and "X1_SHA=" + l.DATA[l.W][2] in s
    assert "cat " + " ".join(["corpora/wikidata.bz2"] * 4) + ' > "$X4.tmp"' in s
    data = (ROOT / "corpora/wikidata.bz2").read_bytes()
    assert hashlib.sha256(data).hexdigest() == l.DATA[l.W][2]
    assert hashlib.sha256(data * 4).hexdigest() == l.DATA[l.X][2]
    runner = (FT / "ft_run.py").read_text()
    assert f"W_SWEEP = {SWEEP}" in runner and f"W_COUNT = {COUNT}" in runner
    assert "PACE_BURST_NS = 4500.0" in runner
    assert '*(["-a"] if imc else [])' in runner
    return [int(z["out_bytes"]) for z in dispatch.sources()[0] if int(z["is_open"])] * 4


def label(c):
    if c["kind"] == "micro":
        return old.cell(c["w"], c["map"], c["pages"], c["pace"])
    return f"insitu-{c['threads']}" + ("-drop" if c.get("drop") else "")


def jobs():
    def micro(widths):
        return [
            dict(kind="micro", w=w, map=m, pages=p, pace=r)
            for w, m, p, r in itertools.product(
                widths, ("shared", "separate"), ("fresh", "populated"), (0, 4500)
            )
        ]

    timed = micro(SWEEP) + IN_SITU
    counted = micro(COUNT) + IN_SITU + [dict(IN_SITU[0], drop=True)]
    for i in range(7):
        for c in timed[i:] + timed[:i]:
            yield ("time", i, c, None)
    for i in range(3):
        for c in counted[i:] + counted[:i]:
            for key in GROUPS:
                yield ("count", i, c, key)
            yield ("imc", i, c, "imc")


def verify_shape(t, lens):
    c, z = t["cellspec"], t["result"]
    assert z["mode"] == c["kind"] and z["anon_huge_kb"] == z["majflt"] == 0
    assert "[madvise]" in z["thp"]
    if c["kind"] == "insitu":
        assert z["threads"] == c["threads"] and z["len"] == N
        assert z["call_us"] > 0 and z["free_us"] > 0
    else:
        assert z["pace_ns"] == c["pace"]
        assert all(z[k] == c[k] for k in ("map", "w", "pages"))
        parts = c["w"] if c["map"] == "separate" else 1
        pages = sum(math.ceil(sum(lens[i::parts]) / 4096) for i in range(parts))
        assert z["bytes"] == sum(lens) == 838_765_216 and z["segments"] == len(lens) == 932
        assert z["map_pages"] == pages and z["wall_us"] > 0
    if t["phase"] != "time":
        assert t["enabled"].keys() == t["counts"].keys()
        assert all(v == 100.0 for v in t["enabled"].values())
        assert all(0 <= v < math.inf for v in t["counts"].values())


def original(d):
    assert d["score.txt"] == b"" and b"KeyError: 'map_pages'" in d["console.log"]
    with tempfile.TemporaryDirectory() as tmp:
        (Path(tmp) / INPUT).write_bytes(d[INPUT])
        verdict = sp.check_output(
            [sys.executable, "-B", "-I", str(FT / "score.py"), INPUT], cwd=tmp
        )
    assert verdict == (FT / "readback/score.txt").read_bytes()
    assert b"VERDICT NO_CONTENTION_UNAVOIDABLE" in verdict
    print("Published score reproduced with documented map_pages correction.")


def records():
    lens = sources()
    d = l.bundle("contended-first-touch-i9", "20261223T164552", BASE)
    assert d["pin.txt"].decode().strip() == l.V35
    assert d["toolchain.txt"].startswith(b"rustc 1.99.1 (58cf8f9c3 2026-10-13)")
    assert d["binaries.sha256"].split()[0].decode() == BIN
    assert d["inputs.sha256"].decode().split() == [l.DATA[l.W][2], "corpora/wikidata.bz2"]
    assert b"6.8.0-57-generic" in d["machine.txt"]
    for k in ("pin.txt", "binaries.sha256", "inputs.sha256", "machine.txt", "probe.json"):
        assert d[k] == (FT / "readback" / k).read_bytes(), k
    meta, *rr = l.rows(d, INPUT)
    assert meta["meta"] and len(rr) == 836
    assert meta["w_sweep"] == SWEEP and meta["w_count"] == COUNT
    host = meta["host"]
    assert host == json.loads(d["probe.json"]) and host["imc"] and not host["symbols"]
    assert host["cpus"] == list(range(10)) and host["main"] == 10
    assert set(host["groups"]) == set(GROUPS) and all(host["groups"].values())
    for r, (phase, rep, c, group) in zip(rr, jobs(), strict=True):
        assert r["cell"] == label(c) and "failed" not in r
        assert (r["phase"], r["rep"], r["cellspec"], r["group"]) == (phase, rep, c, group)
        verify_shape(r, lens)
    original(d)
    print(
        "All 836 records, order, clocks, page budgets and roles. 838765216 B micro, 838800784 B decoder."
    )
    return old.Data(meta, rr), [row for row in rr if row["phase"] == "imc"]


@dataclass(frozen=True)
class Observation:
    name: str
    rep: int
    reads: float
    writes: float
    operation: float
    read_interval: float
    write_interval: float

    @property
    def gb(self):
        return self.reads + self.writes

    @property
    def rate(self):
        return self.gb / self.operation

    @property
    def event_rate(self):
        return self.reads / self.read_interval + self.writes / self.write_interval


def observation(r):
    name = r["cell"]
    assert r["group"] == "imc"
    z = r["result"]
    clock = (
        "wall_us"
        if name.startswith("micro")
        else ("free_us" if name.endswith("-drop") else "call_us")
    )
    values, intervals = [], []
    for ev, line in zip(EVENTS, r["imc_units"], strict=True):
        raw, unit, event, duration, percent, *empty = line.split(",")
        assert ev == event and unit == "MiB" and float(percent) == 100.0
        assert not any(empty) and float(raw) == r["counts"][ev] > 0 and int(duration) > 0
        values.append(float(raw) * 2**20 / 1e9)
        intervals.append(int(duration) / 1e9)
    return Observation(name, r["rep"], *values, z[clock] / 1e6, *intervals)


def fmt(*values):
    print(*(f"{x:.7f}" if isinstance(x, float) else str(x) for x in values))


def charge(d, raw):
    cells = defaultdict(list)
    samples = [observation(r) for r in raw]
    assert len(samples) == 81
    print(
        "row cell rep GBread GBwrite GBtotal op_seconds GBps_op read_s write_s GBps_event read_minus_op_us write_minus_op_us"
    )
    for r in samples:
        fmt(
            "row",
            r.name,
            r.rep,
            r.reads,
            r.writes,
            r.gb,
            r.operation,
            r.rate,
            r.read_interval,
            r.write_interval,
            r.event_rate,
            (r.read_interval - r.operation) * 1e6,
            (r.write_interval - r.operation) * 1e6,
        )
        cells[r.name].append(r)
    assert len(cells) == 27 and cells.keys() == d.imc.keys()
    print(
        "cell name GBmedian GBps_ratio_median GBps_event_ratio_median time_only_median_s GBps_old"
    )
    rates = {}
    for name, group in cells.items():
        assert [r.rep for r in group] == list(range(3))
        observed = [(r.reads, r.writes) for r in group]
        assert all(
            abs(a - b / 1e9) < 1e-12
            for row, ref in zip(observed, d.imc[name], strict=True)
            for a, b in zip(row, ref, strict=True)
        )
        time_rate = None
        if not name.endswith("-drop"):
            assert len(d.t[name]) == 7
            op_t = median(d.wall_ms(name)) / 1000
            time_rate = old.imc_rate(d, name)[2] / 1e9
            assert (
                abs(
                    time_rate
                    - (median(r.reads for r in group) + median(r.writes for r in group)) / op_t
                )
                < 1e-8
            )
        else:
            op_t = None
        stats = (
            median(r.gb for r in group),
            median(r.rate for r in group),
            median(r.event_rate for r in group),
            op_t,
            time_rate,
        )
        fmt("cell", name, *stats)
        rates[name] = stats
    return cells, rates


def analysis(cells, rates):
    controls = [n for n in cells if n.startswith("micro-")]
    assert len(controls) == 24

    def high(j):
        return max((rates[k][j], k) for k in controls)

    b, cell = high(1)
    event, other = high(2)
    published, prior = high(4)
    assert round(published, 1) == 33.9
    fastest, name, index = max((x.rate, x.name, x.rep) for n in controls for x in cells[n])
    fmt("peak_operation", cell, b, "peak_event", other, event, "old", prior, published)
    fmt("peak_individual", name, index, fastest)
    fmt("target_s", TARGET, "capacity_GB", b * TARGET, "GB_per_GB", b / 10)
    for group in ("micro", "insitu", "drop"):
        rows = [
            x
            for n in cells
            for x in cells[n]
            if (
                ("micro" if n.startswith("micro") else "drop" if n.endswith("-drop") else "insitu")
                == group
            )
        ]
        diff = [
            (dt - x.operation) * 1e6 for x in rows for dt in [x.read_interval, x.write_interval]
        ]
        ratios = [x.event_rate / x.rate for x in rows]
        fmt("event_clock_minus_operation_us", group, len(diff), min(diff), median(diff), max(diff))
        fmt("event_over_operation_rate", group, min(ratios), median(ratios), max(ratios))
    print(
        "demand name GB_total GB_per_GB GBps_op pct_op GBps_needed implied_ms shortfall_GB shortfall_pct"
    )
    print("case name kind traffic_GB GBps implied_ms shortfall_GB")
    print("background name round GBps_necessary_to_fit")
    for t in [10, 8]:
        name = f"insitu-{t}"
        m, s = rates[name][:2]
        miss = m - b * TARGET
        fmt(
            "demand",
            name,
            m,
            m * 1e9 / N,
            s,
            100 * s / b,
            m / TARGET,
            m / b * 1e3,
            miss,
            100 * miss / m,
        )
        for key, vol, rate in [
            ("smallest_largest", min(x.gb for x in cells[name]), fastest),
            ("low_demand", m * 0.9, b),
            ("high_rate", m, b * 1.1),
            ("both", m * 0.9, b * 1.1),
            ("event", m, event),
            ("published", m, published),
        ]:
            fmt("case", name, key, vol, rate, 1e3 * vol / rate, vol - rate * TARGET)
        for x in cells[name]:
            fmt("background", name, x.rep, (x.gb - b * TARGET) / x.operation)
    m, s = rates["insitu-10"][:2]
    u = rates["insitu-8"][0]
    results = [
        ("peak", 32 <= b <= 36),
        ("ten_rate", 23 <= s <= 28),
        ("ten_fraction", 0.65 <= s / b <= 0.85),
        ("ten_volume", 3.3 <= m <= 3.6),
        ("eight_extra", 0.2 <= u - m <= 0.6),
        ("shortfall", 0.45 <= m - b * TARGET <= 0.8),
        ("extremes", min(x.gb for x in cells["insitu-10"]) > fastest * TARGET),
        ("less_traffic", 0.9 * m > b * TARGET),
        ("more_service", m > 1.1 * b * TARGET),
        ("required_bandwidth", 40 <= m / TARGET <= 43),
    ]
    for tag, ok in results:
        print("forecast", tag, "held" if ok else "miss")
    print("forecasts", sum(y for _, y in results), "/", len(results))


if __name__ == "__main__":
    assert __debug__
    analysis(*charge(*records()))
