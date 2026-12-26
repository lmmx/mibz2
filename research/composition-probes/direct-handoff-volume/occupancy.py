#!/usr/bin/env python3
"""A conservative bound on packing the verified release's CPU work into ten places."""

from collections import Counter
import contextlib
import io
import itertools
from statistics import median, mean
import subprocess

import ledger as l

AB = "b0a09e0fe2ddb9c8dc432e3ff5f86df714cd6c18"
WALL_Q = 0.05  # half last decimal place, ms
CPU_Q = 0.05 + 0.004
API_Q = 0.0005
TARGET = l.DATA[l.X][1] / 1e7  # bytes/(10^10 bytes/s), expressed in ms


def point(t, w, q, e, dx=0.0, dq=0.0):
    """Margins on E and Q are in ms. Min C uses T_low, max hole uses T_high."""
    assert t > 0 and w >= t - WALL_Q - API_Q and e + dx >= w - WALL_Q
    base = (q - CPU_Q - dq) - (2 * (e + dx) - (w - WALL_Q))
    cmin = base + (t - API_Q)
    upper = (9 * (t + API_Q) - base) / 10
    assert cmin > 0 and upper >= 0, (t, w, q, e, cmin, upper)
    return cmin, upper


def tests():
    # No waiting. 200 ms observed, 100 ms API, ten workers, serial elsewhere.
    c, h = point(100, 200, 1100, 200)
    assert abs(c - 999.8955) < 1e-9 and abs(h - 0.01085) < 1e-9
    c2, h2 = point(100, 200, 1100, 200, 5, 1)
    assert abs(c - c2 - 11) < 1e-9 and abs(h2 - h - 1.1) < 1e-9
    for v in ((101, 100, 1100, 200), (100, 200, 1100, 190), (100, 200, 1105, 200)):
        try:
            point(*v)
        except AssertionError:
            continue
        raise ValueError(v)


def source():
    for rev in (l.BASE, l.V38, l.RELEASE):
        assert (
            subprocess.check_output(
                ["git", "rev-parse", rev + ":examples/ab.rs"], text=True
            ).strip()
            == AB
        )
    code = l.blob(l.V38, "examples/ab.rs").decode()
    for seq in [
        [
            "let t_spawn = machine::unix_ns();",
            "let child = cmd",
            "let o = child.wait_with_output()",
            "let t_exit = machine::unix_ns();",
        ],
        [
            "let w = Threads::watch(std::process::id(), counted);",
            "let t0 = Instant::now();",
            "let res = decode(decoder",
            "let wall = t0.elapsed()",
            "w.finish(true)",
            "let (cpu_self, rss_self)",
            "cpu_self + cpu_kids - startup - sampler - held_s",
        ],
        [
            "fn whole(",
            "marks().read = Some(Instant::now());",
            "let out = call(&data)?;",
            "marks().api = Some(Instant::now());",
            "h.update(&out);",
            "last();",
        ],
        [
            "while !s.load(",
            "(rusage(1).0, away)",
            "fn finish(mut self, own:",
            "self.stop.store(true",
            "let (sampler, away) = handle.join()",
        ],
    ]:
        start = 0
        for term in seq:
            start = code.index(term, start) + len(term)
    assert "const MAX_WORKERS: usize = 10;" in l.blob(l.V38, "src/placed/contiguous.rs").decode()
    print("ab", AB, "source order and worker cap checked")


def read():
    # Reuse original checks for both versions and all 96 records.
    with contextlib.redirect_stdout(io.StringIO()):
        l.release(True)
    d = l.bundle("release-decode-parallel-x4", "20261225T233119", l.RELEASE)
    raw = l.rows(d, "runs.jsonl")
    last = 0
    for row in raw:
        spawn, end = row["t_spawn_unix_ns"], row["t_exit_unix_ns"]
        assert isinstance(spawn, int) and isinstance(end, int)
        assert last <= spawn < end
        last = end
    for r in raw:
        if r["arm"] == "mibz2-whole":
            assert "held_spinner" not in r
            assert r["gate"]["settle_s"] == 2 and r["sampler_s"] >= 0
            names = Counter(r["observed_threads"].split())
            assert names.keys() <= {"ab", "sampler"} and names["sampler"] <= 1, names
            yield r


def main():
    tests()
    source()
    rows = list(read())
    assert len(rows) == 48
    print(
        "file threads round T W Q E E-W proxy upper upper_stress min_CPU min_wall min_busy observed_ab"
    )
    for f, t in itertools.product([l.W, l.X], [10, 20]):
        cell = [r for r in rows if r["threads"] == t and r["corpus"] == f]
        l.check_grid(cell, 12)
        values = []
        for r in sorted(cell, key=lambda x: x["round"]):
            api, w, q = (1000 * r[k] for k in ("api_s", "wall", "cpu"))
            e = (r["t_exit_unix_ns"] - r["t_spawn_unix_ns"]) * 1e-6
            c, u = point(api, w, q, e)
            cs, us = point(api, w, q, e, 5, 1)
            proxy = api - (q - (w - api)) / 10
            assert abs(u - proxy - (2 * (e - w) + 0.1085) / 10) < 1e-8
            values.append(
                (
                    api,
                    w,
                    q,
                    e,
                    e - w,
                    proxy,
                    u,
                    us,
                    c,
                    c / 10,
                    c / (api + API_Q),
                    r["observed_threads"].split().count("ab"),
                )
            )
            l.fmt(f, t, r["round"], *values[-1])
        for fn in (mean, median, min, max):
            l.fmt(f, t, fn.__name__, *map(fn, zip(*values, strict=True)))
        print("outer span excess median hits", 3 <= median(r[4] for r in values) <= 15)
        if f == l.X:
            print(
                "median hit",
                median(r[6] for r in values) < 8,
                "missed ten-ms rows",
                [j for j, r in enumerate(values) if r[6] >= 10],
            )
            for label, k in [("nominal", 0.0), ("stress", 1.1)]:
                minimum = median(r[9] - k for r in values)
                l.fmt(
                    f,
                    t,
                    label,
                    "target",
                    TARGET,
                    "median-min",
                    minimum,
                    "still-to-cut",
                    minimum - TARGET,
                    "min-CPU-cut",
                    (minimum - TARGET) * 10,
                    "max-median-cut",
                    median(r[0] for r in values) + API_Q - minimum,
                    "max-GB/s-from-median",
                    l.DATA[l.X][1] / 1e6 / minimum,
                )
            print("stress upper median below ten", median(r[7] for r in values) < 10)
            print("observed ab count", sorted(Counter(r[11] for r in values).items()))


if __name__ == "__main__":
    main()
