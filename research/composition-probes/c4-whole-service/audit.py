"""Offline checks on the committed record. The full replay instructions are in REPRODUCE.md."""

import argparse
import hashlib
import io
import math
import random
import re
from collections import Counter
from contextlib import redirect_stdout
from pathlib import Path
from tempfile import TemporaryDirectory

from collect import SIZES
from count import validate
from evidence import TARGET, D, extract, read
from guards import main as guard_audit
from pricing import CLOCK, COST, CPU, ENDPOINT, FACTOR, GIFT, WALL, N, S, W, census
from reduce import check
from scheduler import tests


def sources():
    with TemporaryDirectory() as temp:
        path = Path(temp)
        extract(path)
        for f in sorted(path.iterdir()):
            assert (D / f.name).read_bytes() == f.read_bytes(), f
        print("Pinned historical release, graph, fixture and calibration files reproduce")


def cases(parts):
    seen = {}
    calls = 0
    for part in parts:
        rows = read(D / f"errors-{part}.tsv")
        controls = (
            {
                ("stock", "refuse", "0"),
                ("stock", "public", "0"),
                ("stock", "direct", "0"),
                ("diagnostic", "direct", "0"),
                ("diagnostic", "direct", "1"),
            }
            if part == "base"
            else {("dose", "direct", "0"), ("dose", "direct", "1")}
        )
        observed = Counter()
        for r in rows:
            key = r["case"]
            result = r["result"]
            assert seen.setdefault(key, (r["sha256"], result)) == (r["sha256"], result)
            assert len(r["sha256"]) == 64
            if result.startswith("OK "):
                assert r["exact"] == "1"
            else:
                assert r["exact"] == "0" and result.startswith("ERROR Error { kind: ")
                assert ", block: " in result and ", bit: " in result
            observed[key, r["layout"], (r["build"], r["mode"], r["extra"])] += 1
        assert len(seen) == 93
        assert observed == Counter((key, l, c) for key in seen for l in "DJ" for c in controls)
        calls += len(rows)
    failures = [k for k, (_, x) in seen.items() if x.startswith("ERROR")]
    assert len(failures) == 63
    if "dose" in parts:
        assert calls == 1302
    print(
        "Parity",
        len(seen),
        "distinct cases",
        len(failures),
        "errors",
        calls,
        "route comparisons incl controls",
    )


def coverage(phases):
    hashes = {}
    exact = total = volume = traces = 0
    for phase in phases:
        jobs = check(phase, hashes)
        total += len(jobs)
        exact += sum(int(r["exact"]) for r in jobs)
        volume += sum(int(r["size"]) * int(r["exact"]) for r in jobs)
        if phase == "guards":
            continue
        index = read(D / "events" / (phase + ".tsv"))
        traces += len(index)
        assert [r["trace"] for r in index] == [r["trace"] for r in jobs if r["trace"] != "-"]
        assert all(len(r["sha256"]) == 64 for r in index)
        assert (D / "events" / (phase + ".xz")).stat().st_size > 0
        if phase == "verify":
            for r in jobs:
                assert (r["mode"] != "grow") == bool(int(r["fallback"]))
            continue
        summary = read(D / ("service-" + phase + ".tsv"))
        calls = {r["trace"]: r for r in jobs if r["trace"] != "-"}
        assert len(summary) == (8 if phase == "checks" else len(calls))
        for r in summary:
            src = calls[r["trace"]]
            assert r["api"] == src["ns"]
            assert r["crc_bytes"] == r["rank_bytes"]
            if r["file"] == TARGET:
                assert (r["blocks"], r["rank_path"], r["other_chases"], r["bands"]) == (
                    "1724",
                    "928",
                    "4",
                    "2451480",
                )
                assert int(r["overtaken"]) > 0
            assert 0 <= float(r["idle_active"]) <= float(r["epoch"])
            assert int(r["work"]) == int(r["total"]) + int(r["pool_cpu"])
            assert int(r["total"]) == sum(
                int(r[k])
                for k in "front rank induction wire edit chase spell crc misc other".split()
            )
            assert (
                abs(float(r["model_wall"]) - float(r["model_idle"]) - int(r["total"]) / int(r["w"]))
                < 1e-5
            )
            for k in ("again", "added"):
                assert (int(r[k]) > 0) == bool(int(src["extra"]))
    if "dose" in phases:
        assert (total, exact, volume, traces) == (546, 196, 34145095556, 258)
    assert set(hashes) == set(SIZES)
    assert hashes[TARGET] == "a863161270fb45a5"
    print(
        "Valid calls",
        total,
        "full comparisons",
        exact,
        "exact bytes",
        volume,
        "trace entries",
        traces,
    )
    print("Direct arm never fell back, all reported digests match the exact checks")


def projection():
    assert sum(S[k]["cpu_ms"] for k in S) == CPU
    assert abs(sum(COST.values()) + S["magic_scan"]["cpu_ms"] - CPU) < 1e-6
    assert abs(WALL - CPU / W - 3.77139415) < 1e-6
    g = census()
    assert len(g) == 928
    m = sum(r["m"] for r in g.values())
    roots = sum(r["roots"] for r in g.values())
    assert (m, roots) == (105473568, 43297024)
    assert sum(r["bytes"] for r in g.values()) == 835165292
    captured = io.StringIO()
    with redirect_stdout(captured):
        validate(D / "census.tsv")
    assert (D / "census.txt").read_text().endswith(captured.getvalue())
    print("C4 counts match across layouts and pre-edit roots match the prior")
    for r in read(D / "census.tsv"):
        if r["edited"] == "0":
            from timeline import REF

            old = REF[r["case"]][int(r["place"])]
            assert all(old[k] == int(r[k]) for k in ("free", "roots", "longs"))
    saved = (m - roots) / (m + 4 * 199189)
    unit = (
        COST["chase"]
        + COST["spell"]
        - sum(r["longs"] for r in g.values()) * 8.685 * 5.3 / CLOCK / 1e6
    )
    cases = read(D / "forecast.tsv")
    assert len(cases) == 360
    valid = 0
    for r in cases:
        if r["case"] == "base":
            valid += int(r["compatible"])
        assert (float(r["after_scan"]) >= 0) == bool(int(r["compatible"]))
        assert (
            abs(
                float(r["adjusted"])
                - float(r["replay"]) * (FACTOR if float(r["replay"]) > 0 else 1)
            )
            < 2e-7
        )
        assert abs(float(r["time"]) + float(r["adjusted"]) - WALL) < 2e-7
        assert abs(N / 1e6 / float(r["time"]) - float(r["gbps"])) < 2e-7
        if r["case"] == "pack":
            assert (
                abs(float(r["core"]) - (unit * saved - m * int(r["cycles"]) / CLOCK / 1e6)) < 1e-5
            )
            assert float(r["time"]) > ENDPOINT
        if r["case"] == "historical_gift":
            assert abs(float(r["core"]) - GIFT) < 1e-6
        if r["case"] == "pack_wire_pass":
            assert float(r["adjusted"]) < 0.05 * WALL
    assert valid == 9
    print(
        "Whole work conserved",
        valid,
        "of 12 baseline rows compatible (structural sensitivity repeats)",
    )
    print(
        "Gap ms",
        round(WALL - ENDPOINT, 5),
        "gross core ms required",
        round((WALL - ENDPOINT) * W / FACTOR, 4),
    )


def check_pair(row):
    """Recover the primary numbers from call ns, independent of analyze.py and its ordering."""
    phase, layout, n = row["phase"], row["layout"], int(row["n"])
    times = read(D / (phase + ".tsv"))
    calls = {
        (int(r["round"]), int(r["extra"])): r
        for r in times
        if r["layout"] == layout and r["prep"] == "0" and r["build"] != "stock"
    }
    assert len(calls) == 2 * n
    pool = {r["trace"]: int(r["work"]) for r in read(D / ("service-" + phase + ".tsv"))}
    ratios = []
    wall = net = wins = 0
    for i in range(n):
        a, b = calls[i, 0], calls[i, 1]
        assert a["workers"] == b["workers"]
        x, y = int(a["ns"]), int(b["ns"])
        ratios.append(x / y)
        wins += x < y
        wall += y - x
        net += (pool[b["trace"]] - pool[a["trace"]]) / int(a["workers"])
    # Direct products of ratios cross-check the log-based bootstrap.
    rng = random.Random(542)
    sample = sorted(math.prod(rng.choices(ratios, k=n)) ** (1 / n) for _ in range(20000))
    expected = dict(
        gm=math.prod(ratios) ** (1 / n),
        low=sample[500],
        high=sample[-501],
        wins=wins,
        wall=wall / n / 1e6,
        cpu_w=net / n / 1e6,
    )
    for k, value in expected.items():
        assert abs(float(row[k]) - value) < 1e-7, (phase, layout, k, row[k], value)


def results(phases):
    pairs = read(D / "pairs.tsv")
    for p in phases:
        if p in ("main", "over", "dose"):
            for layout in "DJ":
                (row,) = [
                    r
                    for r in pairs
                    if r["phase"] == p and r["layout"] == layout and r["arm"] == "remove_fresh"
                ]
                check_pair(row)
                g = bool(int(row["gate"]))
                assert g == (
                    float(row["high"]) < 1
                    and float(row["cpu_w"]) > 0
                    and float(row["wall"]) >= 0.5 * float(row["cpu_w"])
                )
                assert int(row["n"]) == (8 if p == "over" else 12)
                print(p, layout, "ratio", row["gm"], "interval", row["low"], row["high"], "gate", g)
    code = read(D / "code.tsv")
    for layout in "DJ":
        for build in ("stock", "diagnostic"):
            body = [r for r in code if r["layout"] == layout and r["build"] == build]
            assert len(body) == 14 and all(int(r["instructions"]) > 0 for r in body)
            assert any(int(r["clmul"]) for r in body)
    if "dose" in phases:
        assert len(read(D / "routes.tsv")) == 16
        source_log = (D / "sources.txt").read_text()
        digests = {
            (b, l): d
            for b, l, d in re.findall(
                r"^(stock|diagnostic|census|dose) ([DJ]) ([0-9a-f]{64})$", source_log, re.M
            )
        }
        assert len(digests) == len(set(digests.values())) == 8
        assert source_log.count("unsafe lines unchanged") == 4
        for r in code:
            assert r["sha256"] == digests[r["build"], r["layout"]]
        print("Eight binary identities, stock and diagnostic code ledgers agree")
        for l in "DJ":
            original = (D / f"inherited-{l}.txt").read_text()
            assert original.count(" ... FAILED") == 1
            assert "the_policy_here ... FAILED" in original
            assert "408 passed; 1 failed; 7 ignored" in original
            assert "5 cores of 4 CPUs" in original
            suite = (D / f"tests-{l}.txt").read_text()
            bypass = (D / f"programs-{l}.txt").read_text()
            assert "test result: ok. 409 passed; 0 failed; 7 ignored;" in suite
            assert "838800784 output bytes, 932 programs accepted" in bypass
            assert "1 passed; 0 failed;" in bypass
        print("Both stock suites and independent program-bypass checks passed")


def manifest(write=False):
    """Check the committed evidence even before unpacking any clocks."""
    dest = D / "SHA256SUMS"
    paths = sorted(
        p
        for p in D.rglob("*")
        if p.is_file()
        and p != dest
        and p.name != "audit.txt"
        and p.relative_to(D).parts[0] != "traces"
    )
    lines = []
    for p in paths:
        with p.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        lines.append(f"{digest}  {p.relative_to(D).as_posix()}\n")
    text = "".join(lines)
    if write:
        with dest.open("x") as f:
            f.write(text)
    assert dest.read_text() == text
    print(len(paths), "committed evidence files verified")


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--sources", action="store_true")
    p.add_argument("--pre-dose", action="store_true")
    args = p.parse_args()
    if not args.pre_dose:
        manifest()
    if args.sources:
        sources()
    tests()
    phases = ["main", "over", "guards", "checks", "verify"]
    parts = ["base"]
    if not args.pre_dose:
        phases.append("dose")
        parts.append("dose")
    coverage(phases)
    guard_audit()
    cases(parts)
    projection()
    results(phases)
    print("Record checks passed")


if __name__ == "__main__":
    main()
