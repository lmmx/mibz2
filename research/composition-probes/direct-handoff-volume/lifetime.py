#!/usr/bin/env python3
"""Signed paired contrasts for the two large repeated inputs of the archived r3 i9 study."""

import argparse
import itertools
import json
import math
from pathlib import Path
import re
from statistics import fmean, stdev
import subprocess as sp
import sys
import tempfile

import ledger as l
from stage import HERE, ROOT
from boundary_inputs import source_table
from inputs import digest

PIN = "67c0573e918e6b98808284652fa7c007f0f2f3f9"
R3 = ROOT / "research/whole-output-provisioning/r3"
D = "wikidata-distinct-1200"
GRID = (l.X, D)
ROLES = ["0", "api", "B", "S", "W", "SW", "BSW"]
ROUNDS = {"default": 12, "jcc32": 8}
PREFLIGHT = "bench/release_preflight.py"
sys.path.insert(0, str(ROOT / "bench"))
from release_preflight import t_crit_95  # noqa: E402


def source():
    assert l.blob(PIN, PREFLIGHT) == (ROOT / PREFLIGHT).read_bytes()
    for (
        name
    ) in "score.py run.py run.sh room.rs kept.rs probe.rs expected.json inputs.sha256".split():
        f = R3 / name
        assert f.read_bytes() == l.blob(PIN, str(f.relative_to(ROOT)))
    assert "REUSE = " + json.dumps(ROLES) in (R3 / "run.py").read_text()
    for name, seq in [
        (
            "probe.rs",
            [
                "let u = usage();",
                "let t = Instant::now();",
                "crew = Some(Crew::new(workers))",
                "let call = t.elapsed()",
                "let v = usage();",
                "drop(own);",
                "let free = t.elapsed()",
                "drop((kept, scratch, crew));",
                'status("VmHWM:")',
                "t.elapsed()",
            ],
        ),
        (
            "kept.rs",
            [
                "let mut fresh = Scratches::default();",
                "kept.unwrap_or(&mut fresh)",
                "carry.free = mem::take",
                "decode.epoch_on(",
                "decode.epoch(",
                "kept.free = mem::take",
                "kept.decoders = mem::take",
            ],
        ),
    ]:
        body = (R3 / name).read_text()
        i = 0
        for mark in seq:
            i = body.index(mark, i) + len(mark)
    return json.loads((R3 / "expected.json").read_text())


def references(root, expected):
    """Use libbz2 truth, and only the old safe hash function. No historical decoder is built."""
    raw = root / "inputs"
    src = (R3 / "probe.rs").read_text()
    code = src[src.index("fn hash(") : src.index("fn counters()")]
    assert "unsafe" not in code
    check = """
use std::io::Read;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n: usize = args[2].parse().unwrap();
    let mut bytes = vec![0;n];
    std::fs::File::open(&args[1]).unwrap().read_exact(&mut bytes).unwrap();
    println!("{:016x}", hash(&bytes));
}
"""
    assert "1.99.1 (58cf8f9c3 " in sp.check_output(["rustc", "-V"], text=True)
    table = source_table()
    checks = {
        Path(f).stem: sha
        for sha, f in (x.split() for x in (R3 / "inputs.sha256").read_text().splitlines())
    }
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        p = Path(tmp)
        rs = p / "hash.rs"
        rs.write_text("#![forbid(unsafe_code)]\n" + code + check)
        exe = p / "hash"
        sp.run(["rustc", "--edition=2021", "-O", rs, "-o", exe], check=True)
        for name, original in zip(GRID, [l.X, "wikidata-distinct"], strict=True):
            n, want = expected[name]
            f = raw / (original + ".raw")
            assert digest(f) == table[original][3]
            src = ROOT / "corpora" / (original + ".bz2")
            assert digest(src) == table[original][2]
            path = src
            if name == D:
                path = p / (name + ".bz2")
                line = sp.check_output(
                    [ROOT / "target/release/examples/cut", src, path, "1200"], text=True
                )
                assert "complete blocks 3532 keep 1200 level 9" in line
                assert n == sum(
                    int(row.split()[5])
                    for row in (root / "out/blocks-default/wikidata-distinct-base")
                    .read_text()
                    .splitlines()[1:1201]
                )
            else:
                assert f.stat().st_size == n
            assert digest(path) == checks[name]
            got = sp.check_output([exe, f, str(n)], text=True).strip()
            assert got == want
            print(name, checks[name], n, got, flush=True)


def verify():
    expected = source()
    d = l.bundle("output-reuse-i9", "20261222T210751", PIN)
    assert d["pin.txt"].decode().strip() == l.V35
    assert d["inputs.sha256"] == (R3 / "inputs.sha256").read_bytes()
    assert d["rows.jsonl"] == d["default.jsonl"] + d["jcc32.jsonl"]
    assert "rustc 1.99.1 (58cf8f9c3 " in d["toolchain.txt"].decode()
    keys = {f: sha for sha, f in (s.split() for s in d["binaries.sha256"].decode().splitlines())}
    assert set(keys) == {k + "/release/examples/probe" for k in ROUNDS}
    assert len(set(keys.values())) == 2 and all(
        re.fullmatch("[0-9a-f]{64}", v) for v in keys.values()
    )
    with tempfile.TemporaryDirectory() as tmp:
        f = Path(tmp) / "rows.jsonl"
        f.write_bytes(d["rows.jsonl"])
        verdict = sp.check_output(
            [sys.executable, "-B", R3 / "score.py", "judge", f, R3 / "expected.json"]
        )
        assert verdict == d["verdict.txt"] == (R3 / "results/i9/verdict.txt").read_bytes()
    selected = {}
    records = l.rows(d)
    assert len(records) == 616
    for k in (HERE / "lifetime-inputs.txt").read_text().splitlines():
        name, sha, n, h = k.split()
        assert [int(n), h] == expected[name] and sha.encode() in d["inputs.sha256"]
    assert [s.split()[0] for s in (HERE / "lifetime-inputs.txt").read_text().splitlines()] == list(
        GRID
    )
    for build, n in ROUNDS.items():
        for name in GRID:
            sample = [r for r in records if r["build"] == build and r["cell"] == name]
            order = []
            for i in range(n):
                j = i // 2 % len(ROLES)
                rotated = ROLES[j:] + ROLES[:j]
                order.extend((i, a) for a in (rotated[::-1] if i % 2 else rotated))
            assert [(r["round"], r["arm"]) for r in sample] == order
            for r in sample:
                a = r["arm"]
                assert r["files"] == [name] and r["forced"] is None and r["workers"] == 10
                assert 0 <= r["last_free_ms"] < r["wall_ms"]
                assert len(r["calls"]) == 6
                for lap, c in enumerate(r["calls"]):
                    assert (c["lap"], c["file"]) == (lap, 0)
                    assert [c["out"], c["hash"]] == expected[name]
                    assert c["used"] == (10 if a != "api" else 0) and c["epochs"] == int(a != "api")
                    assert c["crewed"] == 2 * int("W" in a)
                    assert c["warm"] == 10 * int("S" in a and lap > 0)
                    assert not any(c[k] for k in ["grows", "copied", "zeroed", "refused"])
                    assert 0 < c["call_ms"] <= r["wall_ms"] and c["free_ms"] >= 0
                    assert c["minflt"] > 0 and c["user_ms"] > 0 and c["sys_ms"] >= 0
                selected[build, name, r["round"], a] = r
    assert len(selected) == 280
    # A value at the reported zero of kernel CPU is allowed. Check every occurrence.
    zero = [(r["arm"], c["lap"]) for r in selected.values() for c in r["calls"] if c["sys_ms"] == 0]
    assert len(zero) == 12 and all(a == "BSW" and lap > 0 for a, lap in zero)
    print("Recorded zero system CPU retained", len(zero), "BSW repeat calls")
    print(
        "All 616 processes scored identically. 280 large-file processes, 1680 calls, matched controls and order."
    )
    return selected


# Control, then treatment. The named interaction is also computed directly from all four arms.
SPEC = {
    "api-0": {"api": 1, "0": -1},
    "0-S": {"0": 1, "S": -1},
    "W-SW": {"W": 1, "SW": -1},
    "0-W": {"0": 1, "W": -1},
    "S-SW": {"S": 1, "SW": -1},
    "interaction": {"S": 1, "SW": -1, "0": -1, "W": 1},
    "0-B": {"0": 1, "B": -1},
    "SW-BSW": {"SW": 1, "BSW": -1},
    "0-BSW": {"0": 1, "BSW": -1},
}


def interval(v):
    n = len(v)
    assert n in ROUNDS.values()
    mid = fmean(v)
    half = t_crit_95(n - 1) * stdev(v) / math.sqrt(n)
    return mid, mid - half, mid + half


def metric(r, which):
    cs = r["calls"]
    if which == "sequence":
        call = fmean(c["call_ms"] for c in cs)
        free = fmean(c["free_ms"] for c in cs)
        last = r["last_free_ms"]
        return dict(
            call=call,
            free=free,
            last=last,
            charged=call + free + last / 6,
            wall=r["wall_ms"],
            proc=r["cpu_ms"],
        )
    assert which in ("first", "repeat")
    calls = cs[:1] if which == "first" else cs[1:]
    t, u, k, f = [
        fmean(c[key] for c in calls) for key in ("call_ms", "user_ms", "sys_ms", "minflt")
    ]
    c = (u + k) / 10
    return dict(t=t, u=u / 10, k=k / 10, c=c, h=t - c, faults=f)


def contrasts(sample):
    out = {}
    for arm, coefs in SPEC.items():
        assert sum(coefs.values()) == 0
        out[arm] = {
            field: math.fsum(k * sample[name][field] for name, k in coefs.items())
            for field in sample["0"]
        }
    for key in sample["0"]:
        assert abs(out["interaction"][key] - (out["S-SW"][key] - out["0-W"][key])) < 1e-8
        assert abs(out["interaction"][key] - (out["W-SW"][key] - out["0-S"][key])) < 1e-8
        assert abs(out["0-BSW"][key] - sum(out[k][key] for k in ("0-W", "W-SW", "SW-BSW"))) < 1e-8
    for row in out.values():
        if "t" in row:
            assert abs(row["t"] - row["u"] - row["k"] - row["h"]) < 1e-8
            assert abs(row["t"] - row["c"] - row["h"]) < 1e-8
        else:
            assert abs(row["charged"] - row["call"] - row["free"] - row["last"] / 6) < 1e-8
    return out


def summary(records):
    table = {}
    for b, n in ROUNDS.items():
        for name, stage in itertools.product(GRID, ("first", "repeat", "sequence")):
            signal = []
            for rnd in range(n):
                stats = {a: metric(records[b, name, rnd, a], stage) for a in ROLES}
                signal.append(contrasts(stats))
            for a in SPEC:
                both = stage == "sequence"
                fields = (
                    ("call", "free", "last", "charged", "wall", "proc")
                    if both
                    else ("t", "c", "h", "u", "k", "faults")
                )
                table[b, name, stage, a] = {
                    key: interval([rec[a][key] for rec in signal]) for key in fields
                }
    return table


def show(table):
    for sequence in (False, True):
        print(
            "layout input phase contrast",
            "mean_call mean_free last charged low high process_wall low high process_CPU"
            if sequence
            else "T low high C low high H low high U K faults",
        )
        for (build, name, stage, arm), rows in table.items():
            if sequence != (stage == "sequence"):
                continue
            values = []
            for col, result in rows.items():
                values.extend(result if col in ("t", "h", "c", "charged", "wall") else result[:1])
            l.fmt(build, "x4" if name == l.X else "distinct1200", stage, arm, *values)


def decisions(tab):
    defaults = []
    keep = []
    for b, name in itertools.product(ROUNDS, GRID):

        def row(a, stage="first", b=b, name=name):
            return tab[b, name, stage, a]

        cold = row("0-S")
        late = row("0-S", "sequence")
        warm = row("0-S", "repeat")
        crew = row("0-W")
        checks = {
            "cold_H_ge_1.5": cold["h"][0] >= 1.5,
            "cold_H_gt_half_T": cold["t"][0] > 0 and cold["h"][0] > cold["t"][0] / 2,
            "cold_abs_dF_lt_2k": abs(cold["faults"][0]) < 2_000,
            "cold_H_low_gt_0": cold["h"][1] > 0,
            "cold_W-SW_H_gt_0": row("W-SW")["h"][0] > 0,
            "S_late_ge_1": -late["last"][0] >= 1,
            "S_repeat_gain": warm["t"][0] > 0,
            "S_repeat_dF_ge_5k": warm["faults"][0] >= 5000,
        }
        for a in ("0-B", "SW-BSW"):
            part = row(a, "repeat")
            checks[a + "_dF_ge_180k"] = part["faults"][0] >= 180_000
            checks[a + "_K_ge_12"] = part["k"][0] >= 12
        if name == l.X:
            checks["repeat_W_interaction_lt_0"] = row("interaction", "repeat")["t"][0] < 0
            checks["cold_W_lower_le_.30"] = crew["t"][1] <= 0.30
            defaults.append(crew["t"][2] < 0.30)
        keep.append(checks["cold_H_low_gt_0"] and checks["cold_W-SW_H_gt_0"])
        miss = [label for label, ok in checks.items() if not ok]
        print(b, name, len(checks) - len(miss), "/", len(checks), "miss", *(miss or ["none"]))
    print("cold H consistent under scratch controls", all(keep))
    print("both x4 cold crew upper endpoints below .30", all(defaults))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--references", type=Path, help="verify the large-file truth and stop")
    args = p.parse_args()
    assert __debug__
    if args.references is not None:
        references(args.references, source())
    else:
        data = verify()
        table = summary(data)
        show(table)
        decisions(table)
