#!/usr/bin/env python3
"""Check lane_scale against both plain controls and sum integer histograms."""

from collections import Counter
import csv
from pathlib import Path


def rows(stem):
    with (Path(__file__).parent / (stem + ".csv")).open() as file:
        yield from csv.DictReader(file)


def quant(hist, pc):
    threshold = (pc * sum(hist.values()) + 99) // 100
    for d, count in sorted(hist.items()):
        threshold -= count
        if threshold <= 0:
            return d


def analyse():
    plain = [r for r in rows("fold_stream") if r["arm"] == "plain"]
    solo = list(rows("anchor_order"))
    scale = list(rows("lane_scale"))
    costs = list(rows("instruction/scale"))
    forced = list(rows("instruction/scale_unroll"))
    assert len(forced) == len(costs)
    unrolled = {}
    for a, b in zip(costs, forced):
        assert all(a[f] == b[f] for f in ("k", "m", "block", "crc", "assembly"))
        if int(a["k"]) <= 8:
            assert a["walk"] == b["walk"]
    assert len(costs) == len(scale)
    for a, b in zip(scale, costs):
        assert all(a[field] == b[field] for field in ("block", "crc", "m", "k"))
    prior = [r for r in rows("instruction/inline") if r["arm"] == "plain"]
    current = [r for r in costs if r["k"] == "4"]
    assert len(prior) == len(current) == 233
    assert all(
        p["assembly"] == q["assembly"] and p["crc"] == q["crc"] for p, q in zip(prior, current)
    )
    totals = {}
    waves = {}

    def wave(v, p):
        return (
            int(v["edge"])
            - int(v["visit"])
            + sum(int(v[f"h{i}"]) * ((i + p - 1) // p) for i in range(1, 17))
        )

    lanes = list(rows("lane_chains"))
    assert len(plain) == len(solo) == 233 and len(scale) == 5 * len(plain)
    for k in (1, 2, 4, 8, 16):
        blocks = [r for r in scale if int(r["k"]) == k]
        assert len(blocks) == len(plain)
        counts = Counter()
        for r, p, q in zip(blocks, plain, solo):
            for field in ("block", "crc", "m"):
                assert r[field] == p[field] == q[field]
            if k == 4:
                assert all(r[field] == p[field] for field in p.keys() & r.keys())
                assert r["m"] == p["dispatch"] and r["solo"] == q["h0s1"]
            v = {name: int(value) for name, value in r.items()}
            assert v["cold"] == (v["m"] + 15) // 16
            assert sum(v[f"h{i}"] * i for i in range(17)) == v["visit"]
            assert not any(v[f"h{i}"] for i in range(k + 1, 17))
            assert v["total"] == sum(v[x] for x in ("edge", "dict", "write", "assemble", "map"))
            counts.update(v)
        c = counts
        walk, assembly = [
            sum(int(r[key]) for r in costs if int(r["k"]) == k) for key in ("walk", "assembly")
        ]
        totals[k] = (walk + assembly, c["total"])
        u = sum(int(r["walk"]) for r in forced if int(r["k"]) == k)
        unrolled[k] = u + assembly
        print("unroll walk, walk/visit", u, round(u / c["m"], 5))
        print("K", k, "walk, assembly, walk/visit", walk, assembly, round(walk / c["m"], 5))
        print(
            "K",
            k,
            {
                x: c[x]
                for x in (
                    "cold",
                    "solo",
                    "edge",
                    "visit",
                    "dict",
                    "write",
                    "assemble",
                    "map",
                    "all_cold",
                    "total",
                )
            },
        )
        print(
            "refills solo, mixed edge, mixed all",
            *(c[x] - c["cold"] for x in ("solo", "edge")),
            c["total"] - c["all_cold"],
        )
        for kind, key in [("solo", "solo_visit"), ("mixed", "visit")]:
            subset = [r for r in lanes if r["cache"] == kind and int(r["k"]) == k]
            assert [int(r["lane"]) for r in subset] == list(range(k))
            assert sum(int(r["segments"]) for r in subset) == 16 * len(plain)
            assert sum(int(r["visits"]) for r in subset) == c["m"]
            hist = Counter()
            for r in subset:
                bins = list(map(int, r["runs_by_length_from_one"].split()))
                assert sum(d * n for d, n in enumerate(bins, 1)) == int(r["misses"])
                hist.update(dict(enumerate(bins, 1)))
            assert sum(d * n for d, n in hist.items()) == c[key]
            if kind == "mixed":
                assert max(int(b["longest"]) for b in blocks) == max(hist)
            print(
                kind,
                "runs mean p50 p95 p99 max",
                sum(hist.values()),
                round(c[key] / sum(hist.values()), 4),
                *(quant(hist, p) for p in (50, 95, 99)),
                max(hist),
            )
        h = [c[f"h{i}"] for i in range(17)]
        print(
            "batches, mean active, % visits in full main batches, misses outside visits",
            sum(h),
            round(c["m"] / sum(h), 3),
            round(100 * c["busy"] / c["m"], 2),
            c["edge"] - c["visit"],
        )
        for p in range(1, 17):
            waves[k, p] = [wave(r, p) for r in blocks]
        print(
            "waves at P=1,2,3,4,8,16 including serial controls",
            *[sum(waves[k, p]) for p in (1, 2, 3, 4, 8, 16)],
        )
    for a, b in [(4, 8), (8, 16)]:
        ir = totals[b][0] - totals[a][0]
        du = unrolled[b] - unrolled[a]
        print(
            b, "vs", a, "delta instructions, unrolled, fills", ir, du, totals[b][1] - totals[a][1]
        )
        for p in (1, 2, 3, 4, 8, 16):
            delta = [x - y for x, y in zip(waves[b, p], waves[a, p])]
            print(
                "P",
                p,
                "waves saved, blocks ahead, signed Ir/wave saved default and unrolled",
                -sum(delta),
                sum(x < 0 for x in delta),
                round(ir / -sum(delta), 3),
                round(du / -sum(delta), 3),
            )
    print(
        "minimum waves for P=1..16",
        [min(totals, key=lambda k: sum(waves[k, p])) for p in range(1, 17)],
    )


def witness():
    # The geometry only. No assumption about path selection on this fixture.
    m = 512
    core = bytes(i for i in range(127, 158) for _ in range(16)) + bytes(
        [158] * 13 + [159] * 2 + [160]
    )
    assert len(core) == m
    prefix = bytes(range(127))
    for shift in (1, 3):
        last = core[-shift:] + core[:-shift] + bytes(i for i in prefix for _ in range(m))
        psi = sorted(range(len(last)), key=last.__getitem__)
        f = []
        for x in range(m):
            u = x
            for a in prefix + core[x : x + 1]:
                u = psi[u]
                assert last[u] == a
            assert u == (x + shift) % m
            f.append(u)
        # Both shifts are coprime to m. Check the complete primitive cycle too.
        u = 0
        for i in range(len(psi)):
            assert i == 0 or u
            u = psi[u]
        assert not u
        x, d = 0, 0
        while core[x] == core[x + 1] and f[x + 1] == f[x] + 1:
            x, d = f[x], d + 1
            if x % 32 in (0, 31):
                break
        assert (x, d) == (15, 15 // shift)
        print("shift, start, landing, steps, bytes", shift, 0, x, d, 128 * d)


def catalogue():
    base = [r for r in rows("lane_scale") if r["k"] == "4"]
    gaps = list(rows("gap_catalogue"))
    assert len(gaps) == len(base) == 233
    t = Counter()
    for a, b in zip(base, gaps):
        assert all(a[f] == b[f] for f in ("block", "crc", "n", "m"))
        v = {key: int(value) for key, value in b.items()}
        assert v["internal"] == v["mass"] - v["paths"]
        assert v["arcs"] == v["singles"] + v["mass"]
        assert v["cap64"] <= v["cap16"] <= v["cap8"] <= v["cap2"] <= v["internal"]
        assert v["join_ir"] > 0
        t.update(v)
    print("sums", {k: t[k] for k in gaps[0] if k not in ("block", "crc", "maximum")})
    print("longest", max(int(v["maximum"]) for v in gaps))
    print(
        "joins/rank, internal/join, instructions/join, instructions/rank",
        t["joins"] / t["m"],
        t["internal"] / t["joins"],
        t["join_ir"] / t["joins"],
        t["join_ir"] / t["m"],
    )
    print(
        "instructions per optimistic dispatch removed",
        *[t["join_ir"] / t["cap" + d] for d in ("2", "8", "16", "64")],
    )


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Enable assertions")
    witness()
    catalogue()
    analyse()
