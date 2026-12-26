#!/usr/bin/env python3
"""Bracket missing capacity with the sampled caller and outer wall. No elapsed experiment."""

from decimal import Decimal
import itertools
import re
from statistics import mean, median

import ledger as l
import occupancy as o


def source():
    o.source()
    code = l.blob(l.RELEASE, "examples/ab.rs").decode()
    expected = (
        'let Ok(dir) = std::fs::read_dir(format!("/proc/{pid}/task"))',
        'let Ok(st) = std::fs::read_to_string(e.path().join("stat"))',
        "st.rsplit_once(')')",
        "let ticks = f.get(11)",
        "+ f.get(12)",
        "let v = m.entry(tid)",
        "v.1 = v.1.max(ticks)",
        "(rusage(1).0, away)",
        "fn finish(mut self, own: bool) -> Busy",
        "sample_tasks(self.pid, &self.seen, self.cpus.as_ref())",
        "let (sampler, away) = handle.join()",
        "let main = own && tid == self.pid",
        '"main".to_string()',
        ".filter(|x| x.0 * 50 > top)",
        'format!("{k}={:.2}", *t as f64 / HZ)',
        "let w = Threads::watch(std::process::id(), counted)",
        "(res, wall, w.finish(true), 0.0)",
        "let (cpu_self, rss_self) = rusage(0)",
        "cpu_self + cpu_kids - startup - sampler - held_s",
        "const HZ: f64 = 100.0;",
    )
    loc = 0
    for part in expected:
        loc = code.index(part, loc) + len(part)
    print("caller id, user and system fields, order, flags and tick conversion verified")


def nanos(x):
    ns = Decimal(str(x)) * 1_000_000_000
    assert ns == int(ns)
    return int(ns)


def ticks(r):
    # Only the caller is used to estimate background CPU. The rest serve as cross-checks.
    fields = r["thread_cpu"].split()
    assert r["threads_busy"] == len(fields) > 0
    groups = [re.fullmatch(r"([a-zA-Z0-9_-]+)=(\d+\.\d{2})", s) for s in fields]
    assert all(groups), fields
    items = [(m[1], nanos(m[2])) for m in groups]
    main = [value for k, value in items if k == "main"]
    assert len(main) == 1 and main[0] > 0, items
    assert all(value % 10_000_000 == 0 for _, value in items)
    assert all(k in {"main", "ab"} for k, _ in items), items
    assert sum(v for _, v in items) <= nanos(r["cpu"]) + 54_000, items
    return main[0]


def lower(t, q, m, extra=0.0):
    # Credit the background with *all* CPU outside the observed caller.
    return max(0.0, 9 * (t - o.API_Q) - (q + o.CPU_Q) + m - extra) / 10


def interval(r):
    main = ticks(r)
    t, w, q = [nanos(r[k]) for k in ("api_s", "wall", "cpu")]
    outer = r["t_exit_unix_ns"] - r["t_spawn_unix_ns"]
    assert main <= outer
    a, b, c, d, m = [k / 1e6 for k in (t, w, q, outer, main)]
    lo, lo2 = lower(a, c, m), lower(a, c, m, 21)
    _, hi = o.point(a, b, c, d)
    _, hi2 = o.point(a, b, c, d, 5, 1)
    assert 0 <= lo2 <= lo <= hi <= hi2, (lo2, lo, hi, hi2)
    z = 9 * t - q + main - 58_500
    y = 9 * t - q + 2 * outer - w + 108_500
    for x, expected in zip(
        (lo2, lo, hi, hi2),
        (max(0, z - 21_000_000), max(0, z), y, y + 11_000_000),
        strict=True,
    ):
        assert abs(x * 1e7 - expected) < 0.001
    return m, lo, hi, lo2, hi2


def check_bounds():
    # Main and nine partners each busy 100 ms, plus 100 ms serial CPU outside.
    assert lower(100, 1100, 200) == 0
    # 10 ms waiting in each partner. Decreasing the sampled caller is conservative.
    assert abs(lower(100, 1010, 200) - 8.99415) < 1e-12
    assert lower(100, 1010, 190) < lower(100, 1010, 200)


def main():
    check_bounds()
    source()
    rows = list(o.read())
    assert len(rows) == 48
    print("file request round caller_ms lower/10 upper/10 stress_lower/10 stress_upper/10")
    failures = []
    for f, t in itertools.product((l.W, l.X), (10, 20)):
        cell = [r for r in rows if r["threads"] == t and r["corpus"] == f]
        l.check_grid(cell, 12)
        out = []
        for r in sorted(cell, key=lambda x: x["round"]):
            try:
                values = interval(r)
            except (KeyError, AssertionError, ArithmeticError, ValueError) as error:
                failures.append((f, t, r["round"], str(error)))
                continue
            l.fmt(f, t, r["round"], *values)
            out.append(values)
        if len(out) != 12:
            print("unresolved", f, t)
            continue
        m, low, _, low2, _ = map(median, zip(*out, strict=True))
        for fn in (min, mean, median, max):
            l.fmt(f, t, fn.__name__, *(fn(v) for v in zip(*out, strict=True)))
        ok = 40 <= m <= 90 if f == l.W else 190 <= m <= 250
        positive = all(row[1] > 0 for row in out)
        hit = 2 <= low <= 5 if f == l.W else 2.5 <= low <= 5.5
        print(
            "forecasts",
            f,
            t,
            "M",
            ok,
            "lower",
            hit,
            "all_positive",
            positive,
            "stress_above_1",
            low2 > 1,
        )
    print("invalid rows", len(failures), failures)
    assert not failures


if __name__ == "__main__":
    main()
