#!/usr/bin/env python3
"""Price observed length changes on a fixed order. No implementation or elapsed time."""

from collections import Counter, defaultdict
import hashlib
from itertools import product
from pathlib import Path
import sys

import owner
import replay as r
from plan import CostPlanner, apply_composition_overlap
from regrow import inputs, stage

CUTS = (1024, 4096, 65535, 900000)
X4 = "wikidata-x4"
LONG = "wikidata-distinct"
PINS = {
    "src/open/out_tail_tour.rs": "1041f53f1b9d5d97a2b5b08c9c849668912f08b8",
    "src/open/out_tail_tour/program.rs": "77ad63ce07993efe480b91a855c2a8dc4fd20768",
    "src/placed/contiguous.rs": "c550245c91f654cdf368451823ca5d5e38a87655",
}


def checks():
    """Treat the old fitted price as a stress point only."""
    for name, blob in PINS.items():
        content = (stage.ROOT / name).read_bytes()
        assert (
            hashlib.sha1(b"blob " + str(len(content)).encode() + b"\0" + content).hexdigest()
            == blob
        )
    quote = CostPlanner(release="0.5.35").atlas_primitives["pass1_out_zero_byte"]
    assert quote["ns_1t"] == quote["ns_10t"] == 0.045 and "1T OLS" in quote["source"]
    return quote["ns_10t"]


def partition(rows, jobs, cut):
    """Keep the lifetime of a short result disjoint from that of the main vector."""
    now = defaultdict(int)
    main = defaultdict(int)
    short = defaultdict(int)
    t = Counter()
    for row, j in zip(rows, jobs, strict=True):
        carrier = j.carrier
        t["plans"] += 1
        if j.required:
            assert row["paged"] <= j.required <= j.outgoing[0]
            assert row["tape"] <= row["paged"]
            # The previous live portion can contain at most that many tape bytes.
            # This bound is independent of the order of pages and their holes.
            lo = max(0, row["tape"] - j.incoming[0])
            hi = min(row["tape"], j.filled)
            assert 0 <= lo <= hi <= min(j.filled, row["paged"])
            t["tape"] += row["tape"]
            t["lo"] += lo
            t["hi"] += hi
            t["original"] += j.filled
            added = max(0, j.required - now[carrier])
            t["growth"] += added
            now[carrier] += added
            if now[carrier] != j.outgoing[0]:
                t["shift_tape"] += row["tape"]
                t["shift_program"] += 1
                t["max_shift"] = max(t["max_shift"], abs(now[carrier] - j.outgoing[0]))
        elif row["pre"] <= cut:
            t["short_jobs"] += 1
            short[carrier] = max(short[carrier], row["pre"])
        else:
            now[carrier] = row["pre"]
        main[carrier] = max(main[carrier], now[carrier])
    t["carriers"] = len(main)
    t["slots"] = len(short)
    t["max_small"] = sum(short.values())
    t["max_main"] = sum(main.values())
    t["small_pages"] = sum((x + 4095) // 4096 for x in short.values())
    t["hard"] = t["carriers"] * (cut + 24)
    t["save"] = t["original"] - t["growth"]
    assert t["max_small"] <= cut * t["slots"] <= cut * t["carriers"]
    assert t["lo"] <= t["hi"] <= t["original"]
    return t


def costs(t, unit, displacement):
    """Milliseconds if the charged costs are spread evenly over ten workers."""
    costs = (
        8 * t["plans"] + 20 * t["short_jobs"] + 500 * t["slots"] + 1000 * t["small_pages"]
    ) / 1e7
    entire = unit * t["original"] / 1e7
    before = t["save"] * unit / 1e7
    net = before * (1 - displacement) - costs
    final, _ = apply_composition_overlap(125.7675, 125.7675 - net)
    return entire, before, costs, net, 125.7675 - final


def moved(label, rows, totals):
    """Hand only the two aggregate counters to the earlier bounds."""
    y = [row["len"] for row in rows]
    for kind in ("payload", "tape"):
        stock = list(map(owner.CATEGORIES[kind], rows))
        count = totals["moved"]
        amount = totals["moved_output"]
        actual = totals["moved_" + kind]
        least, most = owner.bounds(y, stock, count, amount)
        assert least <= actual <= most
        print("bounds", label, kind, count, amount, least, actual, most)


FIELDS = "original growth save short_jobs slots max_small small_pages max_main hard shift_program shift_tape max_shift".split()


def report(root):
    """Check all 52 orders and price the frozen four ten-request ×4 cases."""
    unit = checks()
    files = (Path(__file__).parent / "replay.txt").read_text().splitlines()
    print("bounds layout arm file request kind moved_count moved_bytes lower actual upper")
    print("overlap layout arm file request fill minimum maximum minimum_share")
    print("split layout arm file request max_other_size", *FIELDS)
    print("price layout arm file request ns_per_B displacement ceiling gross debit net adjusted")
    flags = Counter()
    for layout, arm in product(r.local.LAYOUTS, r.local.ARMS):
        for name, w in r.GRID:
            label = f"{layout} {arm} {name} {w}"
            path = r.trace_path(root, layout, arm, name, w)
            assert f"receipt {label} {inputs.digest(path)}" in files
            rows, jobs = r.read(root, layout, arm, name, w)
            stats = r.analyze(rows, jobs)
            moved(label, rows, stats)
            if w != 10:
                continue

            def decision(k, ok):
                flags[k, "met" if ok else "miss"] += 1
                if not ok:
                    print("miss", label, k)

            cases = {cut: partition(rows, jobs, cut) for cut in CUTS}
            full = cases[900000]
            assert full["growth"] == stats["high"] and full["max_small"] == stats["other"]
            original = partition(rows, jobs, 0)
            assert original["growth"] == stats["fill"] and original["shift_tape"] == 0
            t = cases[4096]
            overlap = t["lo"] / t["original"]
            print("overlap", label, t["original"], t["lo"], t["hi"], f"{overlap:.7f}")
            for cut, k in cases.items():
                assert k["original"] == stats["fill"]
                print("split", label, cut, *(k[key] for key in FIELDS))
            if name == X4:
                decision("overlap", overlap >= 0.55)
                decision("save", t["save"] >= 100000000)
                values = [cases[x]["save"] for x in CUTS[:3]]
                decision("stable", max(values) - min(values) <= 2000000)
                decision("small", t["max_small"] < 65536)
                decision("shift", t["shift_tape"] > t["tape"] / 2)
                for scale, z in product((0.5, 1, 2), (0, 0.5, 1)):
                    charge = costs(t, unit * scale, z)
                    print("price", label, f"{unit * scale:.4f}", z, *(f"{x:.6f}" for x in charge))
                    if scale == 1:
                        decision("below_one", charge[-1] < 1)
                        if z == 0.5:
                            decision("mid", 0.10 <= charge[-1] <= 0.40)
            elif name == LONG:
                decision("long_overlap", overlap >= 0.50)
                decision("long_stock", t["max_small"] < 15000000)
                decision("long_save", t["save"] >= 100000000)
                decision("long_change", abs(full["save"] - t["save"]) > 1000000)
    for (key, result), n in sorted(flags.items()):
        print("decision", key, result, n)


if __name__ == "__main__":
    assert __debug__
    report(Path(sys.argv[1]))
