#!/usr/bin/env python3
"""Use original collection certificates and account only validated cache records."""

from collections import Counter, defaultdict
from itertools import product
from pathlib import Path
import re
import sys
from unittest.mock import patch

from collect import P, SIZES, assets, folder, local
import read_s as old

EVENTS = "Ir Dr Dw I1mr D1mr D1mw ILmr DLmr DLmw ILdmr DLdmr DLdmw Bc Bcm Bi Bim".split()
FIXED = old.EVENTS
PRIOR = (P / "results-S/counts.txt").read_text().splitlines()
LEVELS = ("D1mr", "D1mw", "DLmr", "DLmw", "DLdmr", "DLdmw")


def certificate(layout, item, arm):
    """Read the prior event, endpoint and route count before seeing cache results."""
    i = PRIOR.index(" ".join(["pair", layout, item, *FIXED]))
    r = PRIOR[i + 1 + local.ARMS.index(arm)].split()
    assert r[:2] == [arm, "events"] and r[7] == "boundary"
    calls = int(r[8])
    assert calls > 0
    entries = (P / "results-S/blocks.txt").read_text().splitlines()
    j = next(k for k, s in enumerate(entries) if s.startswith(f"blocks {item} "))
    counts = dict(z.split("=") for z in entries[j + 2].split()[1:])
    assert int(counts["recovered"]) == calls == int(counts["ranks"])
    return calls, int(counts["keys"]), list(map(int, r[2:7]))


def record(root, capacity, item, layout, arm):
    """Every collected event belongs inside the original call edge."""
    dest = folder(root, capacity, item, layout, arm)
    driver, data, truth, exe, expected = assets(root, item, layout, arm)
    size = str(truth.stat().st_size)
    assert (dest / "checked").read_text().split() == [dest.name, exe, size, expected, "0"]
    lines = (dest / "ir").read_text().splitlines()
    trace = (dest / "trace").read_text()
    calls, keys, want = certificate(layout, item, arm)
    for line in [
        "creator: callgrind-3.24.0",
        f"cmd:  {driver} {data} {size}",
        "desc: I1 cache: 32768 B, 64 B, 8-way associative",
        "desc: D1 cache: 32768 B, 64 B, 8-way associative",
        f"desc: LL cache: {capacity * 1024} B, 64 B, {SIZES[capacity]}-way associative",
        "desc: Trigger: Program termination",
        "positions: line",
        "events: " + " ".join(EVENTS),
    ]:
        assert lines.count(line) == 1, line
    with patch.object(old, "EVENTS", EVENTS):
        full, part = old.counters(dest, arm, calls)
    assert f"Command: {driver} {data} {size}\n" in trace
    assert [full[k] for k in FIXED] == want
    routes = {}
    edge = defaultdict(Counter)
    count = Counter()
    for line in lines:
        if m := re.match(r"c?fn=\((\d+)\) (.+)$", line):
            routes[m[1]] = m[2]
    with patch.object(old, "EVENTS", EVENTS):
        for i, line in enumerate(lines):
            if m := re.match(r"cfn=\((\d+)\)", line):
                path = routes[m[1]]
                for key in (old.OLD, old.PLAIN, old.SPARSE, old.WIRE):
                    if path.endswith(key):
                        count[key] += int(lines[i + 1].split()[0].split("=")[1])
                        edge[key].update(old.vector(lines[i + 2].split()[1:]))
    assert edge[old.SPARSE] == part
    active, inactive = (old.OLD, old.PLAIN) if arm == "base" else (old.PLAIN, old.OLD)
    assert not any(edge[inactive].values())
    assert all(0 <= edge[active][e] <= edge[old.WIRE][e] for e in EVENTS)
    assert all(0 <= edge[old.WIRE][e] + part[e] <= full[e] for e in EVENTS)
    print("edges", dest.name, count[active], count[inactive], count[old.SPARSE])
    for label, values in (("all", full), ("writer", edge[old.WIRE]), ("recovery", part)):
        print("events", dest.name, label, *[values[k] for k in EVENTS])
        for suffix in ("r", "w"):
            assert (
                0
                <= values["DLdm" + suffix]
                <= values["DLm" + suffix]
                <= values["D1m" + suffix]
                <= values["D" + suffix]
            )
    return keys, full, part


def misses(v):
    """Unified lower-level data miss events."""
    return v["DLmr"] + v["DLmw"]


def dirty(v):
    """Subset of lower-level data misses that also trigger a write-back."""
    return v["DLdmr"] + v["DLdmw"]


def prices(label, delta, recovery, check):
    """Solve for extra exposed cycles on each event, separately by counting convention."""
    counts = (P / "results-S/blocks.txt").read_text()
    assert "charge probes-ms 0.381266 net-ms 1.340218" in counts
    assert "charge keys-ms 0.641126 net-ms 1.080358" in counts
    assert "MHz 4881.0 " in (P / "prices.txt").read_text()
    for source, count in [
        ("net", misses(delta)),
        ("with_dirty", misses(delta) + dirty(delta)),
        ("all_recovery", misses(recovery)),
    ]:
        for price, amount in [("probes", 1.340218), ("keys", 1.080358)]:
            scale = 1e3 * 4881 * 10 / 4  # cycles per copy per projected ms
            threshold = amount * scale / count if count > 0 else float("inf")
            if price == "probes" and label.startswith("256 "):
                check("60-cycles", threshold > 60)
            print(
                "cost",
                label,
                source,
                price,
                count,
                f"{threshold:.3f}",
                *(f"{amount - cycles * max(count, 0) / scale:.6f}" for cycles in (32, 100, 200)),
            )


def report(root):
    """Report counts slice by slice, preserving signed differences."""
    verdict = Counter()

    def check(label, flag):
        verdict[label, "met" if flag else "miss"] += 1

    print("events job part", *EVENTS)
    print("edges job writer inactive sparse")
    print("delta KiB file layout keys", *LEVELS, "all_data dirty")
    print("ratios KiB file layout reads D1_read LL_read LL_all_data recovery_reads_per_key")
    print("cost KiB file layout convention budget events break_even extra_net_ms_at_32_100_200")
    smaller = {}
    for capacity, item, layout in product(SIZES, local.COUNTED, local.LAYOUTS):
        (p, base, none), (q, trial, recovery) = [
            record(root, capacity, item, layout, a) for a in local.ARMS
        ]
        assert p == q > 0 and not any(none.values())
        delta = {e: trial[e] - base[e] for e in EVENTS}
        label = f"{capacity} {item} {layout}"
        print("delta", label, p, *(delta[k] for k in LEVELS), misses(delta), dirty(delta))
        r = misses(trial) / misses(base)
        kr = recovery["DLmr"] / p
        print(
            "ratios",
            label,
            *(f"{trial[k] / base[k]:.6f}" for k in ("Dr", "D1mr", "DLmr")),
            f"{r:.6f}",
            f"{kr:.6f}",
        )
        if capacity == 256:
            check("reads", trial["Dr"] <= 0.85 * base["Dr"])
            check("D1mr", delta["D1mr"] > 0)
            check("DLmr", 0 < delta["DLmr"] < 1.4 * p)
            check("recovery_share", delta["DLmr"] > 0 and 2 * recovery["DLmr"] >= delta["DLmr"])
            check("recovery_per_key", 0.25 <= kr <= 0.90)
            check("data", r < 1.12)
            smaller[item, layout] = recovery["DLmr"]
        else:
            prior = smaller[item, layout]
            print("recovery_fraction", label, f"{recovery['DLmr'] / prior:.6f}")
            check("large_recovery", recovery["DLmr"] < 0.2 * prior)
            check("large_total", 0.95 <= r <= 1.05)
        if item == "wikidata":
            prices(label, delta, recovery, check)
    assert sum(verdict.values()) == 38
    for (test, result), n in sorted(verdict.items()):
        print("decision", test, result, n)


if __name__ == "__main__":
    assert __debug__
    report(Path(sys.argv[1]).resolve())
