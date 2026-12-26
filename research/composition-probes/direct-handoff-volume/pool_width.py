#!/usr/bin/env python3
"""Keep uncertainty in the active / unused width penalty for the historical block pool."""

from collections import defaultdict, Counter
from itertools import product
from pathlib import Path

import ledger
from observer import ordered

PIN = "6b975d1ccc49abb382249aa347adf0c67a687008"
BASE = "1bc7994bbf8d980a720881b25e911754998373e9"
PATH = "research/composition-probes/par-fused-breadth/"
ARMS = ["stream_default", "inmem_default", "par_fused_into", "par_fused_inmem"]
WIKI = ("wikidata", "wikidata_x4")
PLACES = ["1c_1t", "2c_2t", "4c_4t", "all_4t", "6c_6t", "all_8t", "all_10t"]
METRICS = ("capacity", "cpu", "slack", "majority")
MS = 2000  # one unit = half a microsecond, the display allowance in wall
N = 12


def source():
    """Verify the counter boundaries, input lifetimes, scan and two pool entry points."""

    def get(name):
        return ledger.blob(PIN, name).decode()

    recipe = get(PATH + "run.sh")
    ordered(
        recipe,
        "ROUNDS=${ROUNDS:-12}",
        "AB_ARMS=(" + " ".join(ARMS) + ")",
        "BASE_SHA=" + BASE,
        'ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"',
        '"1c_1t|1|',
        '"all_4t|4|"',
        '"all_8t|8|"',
        '"all_10t|10|"',
        "X4_PLACEMENTS=(",
        "--features par-fused --example par_fused_breadth_bench",
        'run_pinned "$mask"',
        "--verify-sha --expect-bytes",
        "idx=$(( (rd + k) % n_arms ))",
        "idx=$(( (rd + n_arms - 1 - k) % n_arms ))",
        '--expect-bytes "$exp_b"',
    )
    code = get(PATH + "harness/par_fused_breadth_bench.rs")
    ordered(
        code,
        'read_to_string("/proc/self/stat")',
        ".get(7)",
        ".get(11)",
        ".get(12)",
        "user_s: utime / 100.0",
        "sys_s: stime / 100.0",
        "BzReader::parallel_in_memory_as(data, threads, Some(threads.saturating_sub(1)))",
        "reader.fill_buf()",
        "reader.consume(n)",
        "let data: Arc<[u8]> = Arc::from(std::fs::read",
        "let u0 = read_proc_usage();",
        "let t0 = Instant::now();",
        '"par_fused_inmem" => run_inmem_lent(data, threads, true, verify_sha)',
        "par_fused::decode_into(&data, threads, |blk|",
        "black_box(blk[0]);",
        "let wall_s = t0.elapsed()",
        "let u1 = read_proc_usage();",
        "let sha = maybe_out",
    )
    assert "crate::pooled::Lent::new(Shared(Arc::new(data)), workers)" in get("src/read.rs")
    assert '#[cfg(feature = "par-fused")]\npub(crate) use par_fused::Lent;' in get("src/pooled.rs")
    ordered(
        get("src/pooled/par_fused.rs"),
        "if active == 1",
        "spawn_scoped(scope, move || scan_stripe(i))",
        "let mut bits = scan_stripe(0)?;",
        "h.join()",
        "let mut cands = candidates(bytes, cores)?;",
        "let cores = threads.max(1);",
        "Pool::new(data, cores, extra)",
        "stream_fallback(data, threads",
        "let bg = cores.saturating_sub(1);",
        "for _ in 0..bg",
        "pool_ref.worker_loop(k)",
        "sink(&done.bytes);",
        "pool_ref.recycle(done.bytes);",
        "let total_cores = workers.saturating_add(1);",
        "Pool::new(data.clone(), total_cores",
        "for _ in 0..workers",
        "p.worker_loop(k)",
    )
    print("source", PIN, "verified both lifetimes, pool branches, startup, clocks and arm order")


def archive():
    """Use every receipt, verify the complete run order and retain the two cooperative paths."""
    d = ledger.bundle("par-fused-breadth-i9", "20261219T221624", PIN)
    assert d["base-pin.txt"].decode().strip() == BASE
    assert b"commit-hash: 58cf8f9c35b355199727627d07ae34a4e2846d67" in d["toolchain.txt"]
    assert d["cpus-allowed.txt"].decode().split()[-1] == "0-19"
    assert d["physical-cores.txt"].decode().split(":")[1].split() == list(map(str, range(10)))
    assert d["outcome.txt"].startswith(b"VERDICT=PROMOTE_SCOPED(6c_6t,all_8t,all_10t) hard_ok=True")
    assert ledger.rows(d, "malformed_parity.jsonl") == [
        dict(
            malformed_suite=True,
            cases=48,
            threads=[1, 2, 4, 6, 8, 10],
            total_checks=576,
            mismatches=0,
            passed=True,
            build=b,
        )
        for b in ledger.BUILDS
    ]
    binaries = {
        p: h for h, p in (line.split() for line in d["binaries.sha256"].decode().splitlines())
    }
    assert len(set(binaries.values())) == len(binaries) == 4
    for b in ledger.BUILDS:
        h = binaries[f"cargo-cand-{b}/release/examples/par_fused_breadth_bench"]
        assert len(h) == 64 and int(h, 16) > 0
        print("binary", b, h)
    manifest = Path(__file__).parent / "results-S/manifest.txt"
    facts = {}
    for name in WIKI:
        key = name.replace("_", "-")
        (v,) = [
            line.split() for line in manifest.read_text().splitlines() if line.startswith(key + " ")
        ]
        assert v[3] in d["corpus.sha256"].decode()
        assert f"{v[4]}  {name} ({v[2]} bytes)" in d["decoded-ref.sha256"].decode()
        facts[name] = tuple(map(int, v[1:3]))
    raw = ledger.rows(d, "ab.jsonl")
    it = iter(raw)
    groups = defaultdict(list)
    for layout, corpus in product(ledger.BUILDS, ["text", "runs", "pattern", *WIKI]):
        places = PLACES[2:] if corpus == WIKI[1] else PLACES
        for place, i, j in product(places, range(N), range(4)):
            r = next(it)
            arm = ARMS[(i + j if i % 2 == 0 else i + 3 - j) % 4]
            assert [
                r[k] for k in ["build", "corpus", "placement", "round", "order_pos", "mode"]
            ] == [layout, corpus, place, i, j, arm]
            assert r["sha256"] is None and r["rss_kb"] > 0 and r["minflt"] >= 0 and r["wall_s"] > 0
            n = int(place.split("_")[1][:-1])
            assert r["threads"] == n
            if corpus in WIKI and arm in ARMS[2:]:
                assert (r["in_bytes"], r["out_bytes"]) == facts[corpus]
                ticks = [round(r[k] * 100) for k in ("user_s", "sys_s", "cpu_s")]
                assert all(
                    v >= 0 and v / 100 == r[k]
                    for k, v in zip(("user_s", "sys_s", "cpu_s"), ticks, strict=True)
                )
                assert sum(ticks[:2]) == ticks[-1] > 0
                t = round(r["wall_s"] * 1e6)
                assert t / 1e6 == r["wall_s"]
                groups[layout, corpus, arm, place].append(
                    (2 * t, *(10 * MS * x for x in ticks), r["minflt"])
                )
    assert next(it, None) is None and len(raw) == 3168 and len(groups) == 48
    assert all(len(g) == N for g in groups.values())
    print("verified", len(raw), "records", len(groups) * N, "Wikidata pool readings")
    return groups


def box(x, c, n, delta, capacity):
    """Exact linear extrema for a rectangle, optionally cut by 0 <= CPU <= places*time."""
    lo, hi = x - n, x + n
    bot, top = c - delta, c + delta
    if capacity:
        bot = max(0, bot)
        lo = max(lo, bot)
        if top < bot or hi < lo:
            return None
    # For each available X, both ends of its C segment suffice. The upper
    # endpoint only bends when X=top. Its lower endpoint never changes.
    vertices = {lo, hi}
    if capacity and lo <= top <= hi:
        vertices.add(top)
    return extremes((a, b) for a in vertices for b in (bot, min(top, a) if capacity else top))


def extremes(points):
    """Extrema of total, CPU, unused, and the excess of CPU over unused capacity."""
    rows = [(x, c, x - c, 2 * c - x) for x, c in points]
    if not rows:
        return None
    return [(min(v), max(v)) for v in zip(*rows, strict=True)]


def examples():
    """Compare to complete enumeration including empty or clipped intervals."""
    sizes = Counter()
    for x, c, n, delta, cap in product(
        range(11), range(-2, 15), range(1, 5), range(5), (False, True)
    ):
        got = box(x, c, n, delta, cap)
        all_pairs = (
            (a, b)
            for a in range(x - n, x + n + 1)
            for b in range(c - delta, c + delta + 1)
            if not cap or 0 <= b <= a
        )
        assert got == extremes(all_pairs)
        sizes["empty" if got is None else "checked"] += 1
    print("enumeration", *sorted(sizes.items()))


def group(rows, n):
    """Keep signed observations. Ensure each interval is feasible before intersecting."""
    centers = []
    intervals = {}
    for t, u, s, c, f in rows:
        value = n * t
        centers.append([t, u, s, c, f, value, value - c])
    for extra, capped in product([1, 5], [False, True]):
        boxes = [box(n * t, c, n, (20 + extra) * MS, capped) for t, u, s, c, f in rows]
        if any(b is None for b in boxes):
            print("conflict", extra, capped, [i for i, b in enumerate(boxes) if b is None])
            intervals[extra, capped] = None
        else:
            intervals[extra, capped] = [
                (sum(x[0] for x in r), sum(x[1] for x in r)) for r in zip(*boxes, strict=True)
            ]
    return [sum(x) for x in zip(*centers, strict=True)], intervals


def changes(a, b):
    """Groups are independent. Difference endpoints use opposite ends of each interval."""
    assert a is not None and b is not None
    return [(yl - xh, yh - xl) for (xl, xh), (yl, yh) in zip(a, b, strict=True)]


def print_units(*v, den=N * MS):
    """Convert totals only after calculating signs and using all rows."""
    return " ".join(f"{x / den:.6f}" for x in v)


def compare(groups):
    """Compare unpinned pools. Only the one-worker anchor is pinned."""
    book = {}
    print("cell layout corpus arm placement wall user sys cpu capacity slack faults negative")
    for key, rows in groups.items():
        label = " ".join(key)
        n = int(key[-1].split("_")[-1][:-1])
        obs, interval = group(rows, n)
        t, u, s, c, f, x, h = obs
        book[key] = obs, interval
        print(
            "cell",
            label,
            print_units(t, u, s, c, x, h),
            print_units(f, den=N),
            sum(n * t < c for t, u, s, c, f in rows),
        )
    print("loss layout file arm a b ideal_excess cpu slack user system delta_faults")
    print(
        "range layout file arm a b extra capacity_cut L_low L_high cpu_low cpu_high slack_low slack_high majority_low majority_high"
    )
    verdict = Counter()
    for layout, arm in product(ledger.BUILDS, ARMS[2:]):
        for corpus in reversed(WIKI):
            pairs = [(4, 10), (4, 8), (8, 10)]
            if corpus == WIKI[0]:
                pairs.append((1, 10))
            for a, b in pairs:
                k = layout, corpus, arm
                name = " ".join([*k, str(a), str(b)])
                start, first = book[k + ("1c_1t" if a == 1 else f"all_{a}t",)]
                end, last = book[k + (f"all_{b}t",)]
                _, u, s, c, f, x, h = [y - z for y, z in zip(end, start, strict=True)]
                assert x == c + h and c == u + s
                den = N * MS * b
                print("loss", name, print_units(x, c, h, u, s, den=den), print_units(f, den=N))
                bounds = {}
                for r in first:
                    if first[r] is None or last[r] is None:
                        print("unavailable", name, *r)
                        continue
                    delta = changes(first[r], last[r])
                    if not r[1]:
                        assert all(
                            p <= y <= q
                            for (p, q), y in zip(delta, (x, c, h, 2 * c - x), strict=True)
                        )
                    else:
                        assert all(
                            p0 <= p <= q <= q0
                            for (p, q), (p0, q0) in zip(delta, bounds[r[0], False], strict=True)
                        )
                    bounds[r] = delta
                    print(
                        "range",
                        name,
                        *r,
                        print_units(*(j for span in delta for j in span), den=den),
                    )

                def test(desc, ok):
                    verdict[desc, "met" if ok else "miss"] += 1
                    if not ok:
                        print("miss", name, desc)

                def spans_zero(which):
                    return which[0] <= 0 <= which[1]

                if corpus == WIKI[1] and (a, b) == (4, 10):
                    main = x
                    test("loss4", 6 * den <= x <= 13 * den)
                    test("active4", bounds[1, False][1][0] >= 2 * den)
                    test("majority4", (1, True) in bounds and bounds[1, True][3][0] > 0)
                if corpus == WIKI[1] and (a, b) == (4, 8):
                    test("active48", (1, True) in bounds and bounds[1, True][1][0] > 0)
                if corpus == WIKI[1] and (a, b) == (8, 10):
                    test("loss8", 0 <= x <= 6 * den)
                    test("cross8", spans_zero(bounds[1, False][1]))
                if corpus == WIKI[0] and (a, b) == (4, 10):
                    test("shorter", abs(x) < abs(main))
                if a == 1:
                    test("loss1", x > 0)
                    test("majority1", (1, True) in bounds and spans_zero(bounds[1, True][3]))
    for k, v in sorted(verdict.items()):
        print("decision", *k, v)


if __name__ == "__main__":
    assert __debug__
    source()
    examples()
    compare(archive())
