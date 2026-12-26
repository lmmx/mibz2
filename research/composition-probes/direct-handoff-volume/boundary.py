#!/usr/bin/env python3
"""Check the archived #3940 comparison, then analyze CPU and elapsed boundaries."""

import collections
import math
import itertools
import json
from pathlib import Path
import re
from statistics import fmean, median
import subprocess
import sys
import tomllib

import caller
import occupancy as o
import ledger as l
from stage import HERE, ROOT

sys.path.insert(0, str(ROOT / "bench"))
from release_preflight import paired_ratio_ci  # noqa: E402

PIN = "21115bc3d4400290bd5f465c7b2c7987d012da1b"
PATH = "research/composition-probes/program-retained-ranks/"
SCORE = "0f58070ed4988cb37308323eaa75c9f2323c337d"
SOURCES = {
    "examples/ab.rs": o.AB,
    "bench/release_preflight.py": SCORE,
    "Cargo.toml": "b824c6c799b11d3bbbe3b6ddf7a9f43d527ae1f1",
    "rust-toolchain.toml": "9ee8d3dc265028f3c048b0e8688e2032c3b06aa7",
    PATH + "adopt/run.sh": "0479bd9b323ba424cc69d1391049d611b09c09f0",
    PATH + "i9/score.py": "daf08484ce60a727cda4599d525e6760652c0648",
    PATH + "adopt/score.py": "0a74c08b987756570bca2bf8fd7bf19dd3c3e215",
}
B, S = SIDES = ("base", "ranks")
W, X, Y, D = MAIN = ("wikidata", "wikidata-x4", "wikidata-x8", "wikidata-distinct")
FILES = MAIN + (
    "wikidata-b1",
    "wikidata-b2",
    "wikidata-b4",
    "text",
    "runs",
    "pattern",
    "records",
    "random",
)
GRID = {("default", 10): FILES, ("jcc32", 10): FILES, ("default", 20): (X, D, "text")}
ROUNDS = range(12)
PRED = {
    ("default", 10): (0.928, 0.90, 0.96),
    ("jcc32", 10): (0.920, 0.885, 0.955),
    ("default", 20): (0.927, 0.892, 0.962),
}


def references():
    caller.source()
    ids = subprocess.check_output(
        ["git", "rev-parse", *(PIN + ":" + k for k in SOURCES)], cwd=ROOT, text=True
    )
    assert ids.splitlines() == list(SOURCES.values())
    assert (ROOT / "bench/release_preflight.py").read_bytes() == l.blob(
        PIN, "bench/release_preflight.py"
    )
    defaults = tomllib.loads(l.blob(PIN, "Cargo.toml").decode())["features"]["default"]
    assert "front-ranks" in defaults and "program-ranks" not in defaults
    assert "const MAX_WORKERS: usize = 10;" in l.blob(PIN, "src/placed/contiguous.rs").decode()
    lines = (HERE / "boundary-inputs.txt").read_text().splitlines()
    ref = {}
    for line in lines:
        name, sha, n, h = line.split()
        assert name not in ref and len(h) == 16 and re.fullmatch("[a-f0-9]{64}", sha)
        ref[name] = sha, int(n), h
    assert set(ref) == set(FILES)
    for name in [W, X]:
        assert ref[name] == (l.DATA[name][2], l.DATA[name][1], l.DATA[name][3])
    return ref


def digests(raw):
    paths = {}
    for line in raw.decode().splitlines():
        sha, f = line.split()
        assert re.fullmatch("[a-f0-9]{64}", sha) and f not in paths
        paths[f] = sha
    assert len(set(paths.values())) == len(paths)
    return paths


def archive(ref):
    d = l.bundle("front-ranks-adopt-i9", "20261225T004234", PIN)
    assert d["toolchain.txt"].decode().splitlines()[0] == "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
    assert (
        d["machine-code.txt"].decode().splitlines()
        == ["base: as registered", "ranks: as registered"] * 2
    )
    env = json.loads(d["env.json"])
    assert (env["cores"], env["cpus"], env["cpu_quota"]) == (10, 20, None)
    inputs = digests(d["inputs.sha256"])
    assert len(inputs) == len(ref) and {Path(k).stem: v for k, v in inputs.items()} == {
        k: v[0] for k, v in ref.items()
    }
    bins = digests(d["binaries.sha256"])
    assert len(bins) == 4
    saved = json.loads(d["verdict.json"])
    assert saved["verdict"] == "ACCEPT" and len(saved["table"]) == len(GRID)
    used = set()
    cells = {}
    for (layout, threads), names in GRID.items():
        tag = f"{layout} {threads}"
        assert set(saved["table"][tag]) == set(names)
        lines = l.rows(d, f"runs-{layout}-{threads}.jsonl")
        assert len(lines) == 12 * len(names) * 2
        previous = 0
        for r in lines:
            label, file = r["arm"].split("@")
            assert file in bins and label == "mibz2-whole"
            used.add(file)
            family, side = Path(file).parts[-4].split("-")
            assert side in SIDES and family == layout and r["threads"] == threads
            assert r["termination"] == "success" and not r["err"] and r["parallel"] is True
            assert r["cpus"] == ",".join(map(str, range(20))) and "held_spinner" not in r
            assert r["sampler_s"] >= 0 and r["gate"]["settle_s"] == 2
            names_seen = collections.Counter(r["observed_threads"].split())
            assert names_seen.keys() <= {"ab", "sampler"} and names_seen["sampler"] <= 1
            assert previous <= r["t_spawn_unix_ns"] < r["t_exit_unix_ns"]
            previous = r["t_exit_unix_ns"]
            corpus = r["corpus"]
            assert corpus in names and (r["out"], r["hash"]) == ref[corpus][1:]
            clocks = [r[k] for k in ("api_s", "read_s", "verify_s")]
            assert min(clocks) > 0 and sum(clocks) <= r["wall"] + 0.000052
            assert r["rss_kb"] > 0 and r["cpu"] > 0
            i = r["round"]
            assert i in ROUNDS
            dst = cells.setdefault((layout, threads, corpus), {}).setdefault(i, {})
            assert side not in dst
            dst[side] = r
    assert used == set(bins)
    assert sum(len(v) for v in cells.values()) == 12 * 27
    for (layout, t, name), cell in cells.items():
        assert set(cell) == set(ROUNDS) and all(set(x) == set(SIDES) for x in cell.values())
        saved_cell = saved["table"][f"{layout} {t}"][name]
        g, lo, hi = ratio(cell, "wall")
        rss = [median(cell[i][a]["rss_kb"] for i in ROUNDS) for a in SIDES]
        recorded = [saved_cell[k] for k in ["ratio", "lo", "hi", "base_ms", "ranks_ms", "rss"]]
        computed = [g, lo, hi, *medians(cell, "wall"), rss[1] / rss[0]]
        assert all(
            math.isclose(x, y, rel_tol=1e-10) for x, y in zip(recorded, computed, strict=True)
        ), (layout, t, name)
    print("648 rows, 27 child-wall comparisons reproduced. 12 input and output references matched.")
    return cells


def ratio(cell, field):
    return paired_ratio_ci(*([cell[i][a][field] for i in ROUNDS] for a in (S, B)))


def medians(cell, field):
    return [1000 * median(cell[i][a][field] for i in ROUNDS) for a in SIDES]


def report_pairs(cells):
    print("layout request file Wbase Wranks Wrat Wlow Whigh Tbase Tranks Trat Tlow Thigh")
    below, supports, matches = [], [], []
    for key, cell in cells.items():
        layout, t, name = key
        w = ratio(cell, "wall")
        api = ratio(cell, "api_s")
        print(
            *key, *(f"{v:.6f}" for v in (*medians(cell, "wall"), *w, *medians(cell, "api_s"), *api))
        )
        if name in MAIN:
            below.append(api[0] < w[0])
            if name in (X, D):
                supports.append(api[2] < 1)
            if name == X:
                p, lo, hi = PRED[layout, t]
                matches.append(lo <= api[0] <= hi)
                print("prediction", layout, t, p, "error", f"{api[0] - p:+.6f}", "hit", matches[-1])
    for label, flags in [
        ("API point lower", below),
        ("API high below one", supports),
        ("point in band", matches),
    ]:
        print(label, sum(flags), "/", len(flags))


def quantities(r):
    t, w, q, read, verify = [r[k] * 1000 for k in ("api_s", "wall", "cpu", "read_s", "verify_s")]
    cpu = (q - w + t) / 10
    hole = t - cpu
    _, lo, hi, stress_l, stress_h = caller.interval(r)
    return dict(
        w=w,
        t=t,
        read=read,
        verify=verify,
        other=w - t - read - verify,
        outside=w - t,
        cpu=cpu,
        hole=hole,
        lo=lo,
        hi=hi,
        stress_l=stress_l,
        stress_h=stress_h,
    )


def diffs(a, b):
    keys = ["w", "t", "read", "verify", "other", "outside", "cpu", "hole"]
    out = {k: a[k] - b[k] for k in keys}
    # W is the saved child time. Each endpoint of a difference gets API rounding.
    assert abs(out["w"] - sum(out[k] for k in ["read", "t", "verify", "other"])) < 1e-8
    assert abs(out["t"] - out["cpu"] - out["hole"]) < 1e-8
    for k, h, lower in [("c", "hi", "lo"), ("s", "stress_h", "stress_l")]:
        out[k + "low"] = out["t"] - 0.001 - a[h] + b[lower]
        out[k + "high"] = out["t"] + 0.001 - a[lower] + b[h]
        assert out[k + "low"] <= out[k + "high"]
    return out


def account(cells):
    print(
        "Means in ms, positive = saved with ranks. cpu and hole are proxies. c and s bound CPU/10 saving."
    )
    names = [
        "w",
        "t",
        "read",
        "verify",
        "other",
        "outside",
        "cpu",
        "hole",
        "clow",
        "chigh",
        "slow",
        "shigh",
    ]
    print("layout request file", *names)
    nominal = []
    stress = []
    scales = {}
    for key, cell in cells.items():
        layout, t, name = key
        if name not in MAIN:
            continue
        seq = {side: [quantities(cell[i][side]) for i in ROUNDS] for side in SIDES}
        out = [diffs(a, b) for a, b in zip(seq[B], seq[S], strict=True)]
        values = {k: fmean(row[k] for row in out) for k in names}
        l.fmt(*key, *[values[k] for k in names])
        if name == X:
            nominal.append(values["clow"] > values["t"] / 2 and values["t"] > 0)
            stress.append(values["slow"] > 0)
            if (layout, t) == ("default", 10):
                l.fmt(
                    "default forecast 9 error",
                    values["t"] - 9,
                    "hits",
                    5 <= values["t"] <= 13,
                    abs(values["hole"]) < 1,
                    abs(values["outside"]) < 2,
                )
        if t == 10 and name in (W, X, Y):
            for side in SIDES:
                scales[layout, side, name] = seq[side]
    assert len(nominal) == len(stress) == 3
    print("nominal majority", nominal, "stress positive", stress, "decision", all(nominal + stress))
    return scales


def size_checks(scales):
    print("layout role clock stat intercept slope prediction observed residual rel_error")
    for layout, side in itertools.product(l.BUILDS, SIDES):
        rows = [scales[layout, side, name] for name in [W, X, Y]]
        for key in ("t", "cpu", "hole"):
            result = []
            for a, b, c in zip(*rows, strict=True):
                slope = (b[key] - a[key]) / 3
                intercept = a[key] - slope
                pred = intercept + 8 * slope
                result.append([intercept, slope, pred, c[key], c[key] - pred])
            for fn in (fmean, median):
                z = [fn(v) for v in zip(*result, strict=True)]
                # Report relative residual against the observed central value.
                l.fmt(layout, side, key, fn.__name__, *z, z[-1] / z[-2])
                if fn == fmean and key != "cpu":
                    print("in band", abs(z[-1]) <= (0.05 * z[-2] if key == "t" else 2))


if __name__ == "__main__":
    comparisons = archive(references())
    report_pairs(comparisons)
    size_checks(account(comparisons))
