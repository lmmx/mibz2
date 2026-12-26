#!/usr/bin/env python3
"""Read the historical single-place width contrasts and their equal-width controls."""

from collections import defaultdict, Counter
from fractions import Fraction as F
from itertools import product
from pathlib import Path

import ledger
from observer import average, emit, ordered
import pool_width as p

STUDIES = [
    ("20", "20261220T120845", "6d1c8efa410ad72cd7e60248addac4e6857fb848"),
    ("24", "20261224T032220", "06f2cce2d3761bfaf1ba151aa2fd870a1956e42b"),
]
DIR = "research/composition-probes/par-fused-lowt/"
MS, N = p.MS, p.N
WIDTHS = [2, 3, 4, 6]
PLACES = [f"{mask}_{n}t" for n in range(1, 5) for mask in (f"{n}c", "all")] + ["all_6t"]
ARMS = p.ARMS + ["par_fused_spare_into", "par_fused_spare_inmem"]
CORPORA = ["text", "runs", "pattern", *p.WIKI]


def source(pin):
    """Check placement, pool width, receipt fields and why the thread sample is separate."""

    def get(name):
        return ledger.blob(pin, name).decode()

    ordered(
        get(DIR + "run.sh"),
        "ROUNDS=${ROUNDS:-12}",
        "STRICT_ARMS=(" + " ".join(p.ARMS) + ")",
        "SPARE_ARMS=(" + " ".join(ARMS) + ")",
        "RUSTUP_TOOLCHAIN=1.99.1",
        'ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"',
        "spare_for()",
        "local s=$((t + 1))",
        '"$s" -gt "$N_PHYS"',
        '"all_1t|1||0"',
        *(f'"all_{n}t|{n}||1"' for n in WIDTHS),
        "X4_PLACEMENTS=(",
        '"all_4t|4||1"',
        '"all_6t|6||1"',
        "--features par-fused --example par_fused_lowt_bench",
        'sp=$(spare_for "$threads")',
        'run_pinned "$mask"',
        "--verify-sha --expect-bytes",
        'PEAK_THREADS["$b|$c|$pl|$arm"]=$pt',
        "threads_telemetry.jsonl",
        'sp=$(spare_for "$threads")',
        "idx=$(( (rd + k) % n_arms ))",
        "idx=$(( (rd + n_arms - 1 - k) % n_arms ))",
        'raw=$(run_pinned "$mask"',
        '--spare-cores "$sp"',
        "pt=${PEAK_THREADS[",
        'd["peak_os_threads"]=int(sys.argv[7])',
        '>> "$O/ab.jsonl"',
    )
    ordered(
        get(DIR + "harness/par_fused_lowt_bench.rs"),
        'read_to_string("/proc/self/stat")',
        ".get(7)",
        ".get(11)",
        ".get(12)",
        "user_s: utime / 100.0",
        "sys_s: stime / 100.0",
        "BzReader::parallel_in_memory_as(data, threads, pool_workers)",
        "if keep_bytes && sampled < 8",
        "read_os_threads()",
        "let data: Arc<[u8]> = Arc::from(std::fs::read",
        "let u0 = read_proc_usage();",
        "let t0 = Instant::now();",
        "Some(threads.saturating_sub(1))",
        "Some(spare_total.saturating_sub(1))",
        "decode_into(&data, threads,",
        "if verify_sha && sampled < 8",
        "read_os_threads()",
        "decode_into(&data, spare_total,",
        "if verify_sha && sampled < 8",
        "read_os_threads()",
        "let wall_s = t0.elapsed()",
        "let u1 = read_proc_usage();",
    )
    ordered(
        get("src/read.rs"),
        "if let Err(delivered) = self.lent.next()",
        "self.hand_over(delivered)",
        "fn parallel_in_memory_as",
        "Some(workers)",
        "Lent::new(Shared(Arc::new(data)), workers)",
    )
    pool = get("src/pooled/par_fused.rs")
    assert pool == ledger.blob(p.PIN, "src/pooled/par_fused.rs").decode()
    ordered(
        pool,
        "let cores = threads.max(1);",
        "Pool::new(data, cores, extra)",
        "stream_fallback(data, threads",
        "let bg = cores.saturating_sub(1);",
        "let total_cores = workers.saturating_add(1);",
        "Pool::new(data.clone(), total_cores",
        "for _ in 0..workers",
    )
    print("source", pin, "same pool file, caller included, clocks in ticks")


def receipt(stamp, pin):
    """Validate provenance, hashes, malformed checks and independent digest records."""
    d = ledger.bundle("par-fused-lowt-i9", stamp, pin)
    assert b"commit-hash: 58cf8f9c35b355199727627d07ae34a4e2846d67" in d["toolchain.txt"]
    assert d["cpus-allowed.txt"].decode().split()[-1] == "0-19"
    assert d["physical-cores.txt"].decode().split(":")[1].split() == list(map(str, range(10)))
    assert b"hard_ok=True builds=default,jcc32" in d["outcome.txt"]
    assert ledger.rows(d, "malformed_parity.jsonl") == [
        dict(
            malformed_suite=True,
            cases=48,
            threads=list(range(1, 8)),
            total_checks=672,
            mismatches=0,
            passed=True,
            build=b,
        )
        for b in ledger.BUILDS
    ]
    binaries = {
        name: h for h, name in (r.split() for r in d["binaries.sha256"].decode().splitlines())
    }
    assert len(set(binaries.values())) == len(binaries) == 2
    for b in ledger.BUILDS:
        h = binaries[f"cargo-{b}/release/examples/par_fused_lowt_bench"]
        assert len(h) == 64 and int(h, 16) > 0
        print("binary", b, h)
    ref = {}
    for raw in d["decoded-ref.sha256"].decode().splitlines():
        digest, name, num, unit = raw.split()
        assert name not in ref and unit == "bytes)" and len(digest) == 64
        ref[name] = (digest, int(num[1:]))
    assert list(ref) == CORPORA
    manifest = Path(__file__).parent / "results-S/manifest.txt"
    facts = {}
    for c in p.WIKI:
        (v,) = [
            s.split()
            for s in manifest.read_text().splitlines()
            if s.startswith(c.replace("_", "-") + " ")
        ]
        assert v[3] in d["corpus.sha256"].decode()
        assert ref[c] == (v[4], int(v[2]))
        facts[c] = int(v[1])
    return d, ref, facts


def archive(stamp, pin):
    """Replay all recorded cells, including the discarded timings from verification."""
    source(pin)
    d, ref, facts = receipt(stamp, pin)
    checks = iter(ledger.rows(d, "threads_telemetry.jsonl"))
    runs = iter(ledger.rows(d, "ab.jsonl"))
    seen = 0
    groups = defaultdict(list)
    peaks = Counter()
    for layout, c in product(ledger.BUILDS, CORPORA):
        for place in PLACES[-3:] if c == p.WIKI[1] else PLACES:
            n = int(place.split("_")[1][:-1])
            free = place.startswith("all")
            modes = ARMS if free and n in WIDTHS else p.ARMS
            peak = {}
            for mode in modes:
                v = next(checks)
                assert [v[k] for k in ("build", "corpus", "placement", "threads", "mode")] == [
                    layout,
                    c,
                    place,
                    n,
                    mode,
                ]
                assert (v["sha256"], v["out_bytes"]) == ref[c]
                peak[mode] = (v["peak_os_threads"], v["in_bytes"])
                if c in p.WIKI:
                    assert v["in_bytes"] == facts[c]
                    if free and mode in ARMS[2:]:
                        peaks[v["peak_os_threads"] - n - ("spare" in mode)] += 1
            for i, j in product(range(N), range(len(modes))):
                v = next(runs)
                seen += 1
                mode = modes[(i + j if i % 2 == 0 else i - 1 - j) % len(modes)]
                assert [
                    v[k]
                    for k in (
                        "build",
                        "corpus",
                        "placement",
                        "threads",
                        "mode",
                        "round",
                        "order_pos",
                    )
                ] == [layout, c, place, n, mode, i, j]
                assert v["sha256"] is None and v["out_bytes"] == ref[c][1]
                assert (v["peak_os_threads"], v["in_bytes"]) == peak[mode]
                assert v["rss_kb"] > 0 and v["minflt"] >= 0
                fields = ("user_s", "sys_s", "cpu_s")
                ticks = [round(v[k] * 100) for k in fields]
                assert all(t >= 0 and t / 100 == v[k] for k, t in zip(fields, ticks, strict=True))
                assert sum(ticks[:2]) == ticks[-1]
                t = round(v["wall_s"] * 1e6)
                assert t > 0 and t / 1e6 == v["wall_s"]
                if not free or c not in p.WIKI or mode not in ARMS[2:]:
                    continue
                assert ticks[-1] > 0
                dest = groups[
                    layout,
                    c,
                    mode.removeprefix("par_fused_").removeprefix("spare_"),
                    n,
                    "spare" in mode,
                ]
                assert len(dest) == i
                dest.append((2 * t, *(10 * MS * x for x in ticks), v["minflt"]))
    assert next(checks, None) is next(runs, None) is None
    assert seen == 4608 and len(groups) == 52 and all(len(v) == N for v in groups.values())
    print(
        "verified",
        seen // N,
        "verification calls",
        seen,
        "measured",
        len(groups) * N,
        "retained",
        "peak differences",
        sorted(peaks.items()),
    )
    return groups


def control(observations, test):
    """Compare the two labels for the same paid width, before any extra-worker contrast."""
    print("equal day layout arm paid wall_spare wall_strict relative_delta delta_faults")
    for day, groups in observations.items():
        for layout, arm, n in product(ledger.BUILDS, ["into", "inmem"], [3, 4]):
            k = layout, p.WIKI[0], arm
            a, b = [
                p.group(groups[k + (m, extra)], n)[0] for m, extra in ((n - 1, True), (n, False))
            ]
            x, y = F(a[0], N * MS), F(b[0], N * MS)
            change = (x - y) / y
            f = F(a[4] - b[4], N)
            name = f"{day} {layout} {arm} {n}"
            emit("equal", name, x, y, change, f)
            test(name, "equal_time", abs(change) * 50 < 1)
            test(name, "equal_faults", abs(f) < 300)


def ranges(name, lo, hi):
    """No rounding until output. Conflicts cannot count as support for a prediction."""
    ambiguous = False
    for extra, cap in product([1, 5], [False, True]):
        k = extra, cap
        if lo[k] is None or hi[k] is None:
            print("invalid", name, extra, int(cap))
            continue
        r = p.changes(lo[k], hi[k])
        emit("limits", name, extra, int(cap), *(F(x, N * MS) for v in r[1:3] for x in v))
        if k == (1, True):
            ambiguous = r[1][0] < 0 < r[1][1]
    return ambiguous


def contrast(day, k, groups, a, b, paired, test):
    """Charge the product of width and wall, preserving signed residuals."""
    layout, c, arm = k
    x = groups[k + (a, False)]
    y = groups[k + (a if paired else b, paired)]
    u0, lo = p.group(x, a)
    u1, hi = p.group(y, b)
    ta, tb = F(u0[0], MS * N), F(u1[0], MS * N)
    _, user, system, cpu, faults, cost, slack = [
        F(m - n, N if j == 4 else N * MS) for j, (m, n) in enumerate(zip(u1, u0, strict=True))
    ]
    assert cost == b * tb - a * ta == cpu + slack and cpu == user + system
    realized = b * (ta - tb) / ((b - a) * ta)
    name = f"{day} {layout} {c} {arm} {a} {b}"
    emit("step", name, ta, tb, realized, cost, cpu, slack, user, system, faults)
    ambiguous = ranges(name, lo, hi)
    if not paired:
        assert c == p.WIKI[0] and (a, b) == (1, 4)
        test(name, "one_to_four", 0 < cost < 35)
        test(name, "one_faults", faults > 2800)
        return
    pair = [F(b * j[0] - a * i[0], MS) for i, j in zip(x, y, strict=True)]
    inc = [j[4] - i[4] for i, j in zip(x, y, strict=True)]
    assert b == a + 1 and average(pair) == cost and average(inc) == faults
    first, last = average(pair[:6]), average(pair[6:])
    pos = sum(z > 0 for z in pair)
    emit("pairs", name, first, last, pos, F(pos, N), min(inc), max(inc), sum(z > 0 for z in inc))
    if c == p.WIKI[1]:
        test(name, "realized", realized * 5 >= 4)
        test(name, "cost_x4", 4 <= cost <= 22)
        test(name, "halves", min(first, last) > 0)
        test(name, "rounds", pos >= 8)
        test(name, "cpu", ambiguous)
        test(name, "mean_faults", 800 <= faults <= 1100)
        test(name, "all_faults", min(inc) > 0)
        test(name, "min_faults", min(inc) < 800)
    elif a >= 4:
        test(name, "cost_x1", 1 <= cost <= 14)
        test(name, "faults_x1", 1000 <= faults <= 1450)


def main():
    """Score controls, unpaired range checks and the paired contrasts in sequence."""
    observations = {day: archive(stamp, pin) for day, stamp, pin in STUDIES}
    decisions = Counter()

    def test(name, key, ok):
        decisions[key, "met" if ok else "miss"] += 1
        if not ok:
            print("miss", key, name)

    control(observations, test)
    name = "day layout corpus arm a b"
    print(
        "step",
        name,
        "wall_a wall_b saving_over_ideal K delta_cpu delta_unused delta_user delta_system faults",
    )
    print("limits", name, "extra cap cpu_low cpu_high unused_low unused_high")
    print("pairs", name, "K_first K_last K_positive fraction min_faults max_faults positive_faults")
    for day, groups in observations.items():
        for k in product(ledger.BUILDS, p.WIKI, ["into", "inmem"]):
            if k[1] == p.WIKI[0]:
                contrast(day, k, groups, 1, 4, False, test)
            for a in WIDTHS if k[1] == p.WIKI[0] else [4, 6]:
                contrast(day, k, groups, a, a + 1, True, test)
    for k, v in sorted(decisions.items()):
        print("decision", *k, v)
    assert sum(decisions.values()) == 208


if __name__ == "__main__":
    assert __debug__
    main()
