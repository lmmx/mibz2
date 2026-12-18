"""A performance model of mibz2's streaming reader on the i9-10900K, version 1.

    python3 -I research/performance-model/model.py predict > research/performance-model/predictions.tsv

Every number below carries its status (README.md, "Status of every term"):
  proved   - follows from the code or a proof, holds on any machine
  counted  - an exact count on the pinned Wikidata file (counts/), independent of the machine
  assumed  - a machine parameter taken as given, not measured here
  measured - a price or time measured on a named machine, build and commit

The model never reads the outcome rows of releases.tsv. It reads, for each release R, only
the predecessor's own release-scaling run (inputs/baseline.tsv, the run where the predecessor
was the new arm) and the CI half-widths of releases before R (for the detection threshold).

Relations (README.md has the reasoning):
  R1 roofline   wall(T) = c + max(S, W/N, (W + S + O)/cores, Q/BW)
  R2 kappa      kappa = d wall / d W, read off whichever bound binds (no parameter)
  R3 Amdahl     a phase's change in price moves W by count x change in price
  R4 spill      a worker's touched footprint F spills when N.F exceeds the effective L3;
                spilled bytes Q = 2 phi F a block, phi = max(0, 1 - L3eff/(N F)); they stall
                the workers sharing the DRAM bandwidth: W += Q N / BW
  R5 chains     a walk of D dependent loads of latency L over c concurrent chains takes D L / c
  R6 plan       workers N, kernel and cores at T come from the release's code (counted)
  R7 routing    the kernel each block takes comes from the counts (counted)
  R8 detection  a predicted change is called only beyond max(delta_T, layout floor)
"""

import csv
import gzip
import math
import statistics
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
THREADS = (1, 4, 8, 10, 20)
MB = 1e6
MIB = 1 << 20

# --------------------------------------------------------------------------- machine (i9-10900K)
MACHINE = {
    "L3": (20 * MIB, "assumed", "Intel spec: 20 MiB shared inclusive L3"),
    "L3_share": (
        0.8,
        "assumed",
        "fraction of the L3 a worker's data can hold (code, scanner, reader "
        "and other lines take the rest); the repo's own plans use 0.7-0.8 (src/parallel.rs "
        "cap 0.7 x L3; 2026-11-17 cache blog 0.8 x L3)",
    ),
    "L2": (256 << 10, "assumed", "Intel spec: 256 KiB private L2 a core"),
    "BW": (
        33.1e9,
        "measured",
        "DRAM ceiling 33.1 GB/s: knee/run-20261117T230729Z (build 399d33d6); "
        "32.95 GB/s read at 10T, research/composition-probes/i9-bandwidth-budget (e86a167b)",
    ),
    "L3_lat_loaded_ns": (
        65 / 4.9,
        "measured",
        "L3 hit 65 cycles at 7 workers (2026-11-17 cache blog, "
        "lazy Cells, about 0.5.4) at the 4.905 GHz effective clock of the T97 phase table",
    ),
    "lanes_busy": (
        3.15,
        "measured",
        "four-lane walk keeps 3.15 lanes busy on average "
        "(docs/site/blog/2026-11-28-four-lanes-forward.md, i9, base 0.5.17)",
    ),
    "layout_floor": (
        0.03,
        "measured",
        "a build's layout alone moves a cell about 2-3%: synthesis 43 "
        "(2026-11-30, per-cell layout offsets ~2%, half-width 3.2%) and JCC-32B 8.5% on "
        "unchanged code (2026-12-17 deferred-tour-writer-cost, VM). A predicted change "
        "smaller than this is not a prediction",
    ),
}


def m(key):
    return MACHINE[key][0]


def cores(t):
    """R6: the physical cores a run of t threads may use; 1-10 pinned one a core, 20 unpinned on
    all 10 (SMT siblings counted as no extra throughput: assumed, as the plan code assumes)"""
    return min(t, 10)


# --------------------------------------------------------------------------- plans (R6, counted)
# family, workers, kernel on full blocks. From src/parallel.rs at each tag (plan_with, trim cells,
# the 0.5.26 pinned-4 change) and confirmed by the thread names release-scaling recorded
# (inputs/baseline.tsv `workers`). At 1 thread the reader decodes on the calling thread.
PLANS = {
    "0.5.0": {
        1: ("serial", 1, "cells"),
        4: ("workers", 4, "cells"),
        8: ("workers", 8, "lazy"),
        10: ("teams", 3, "coop"),
        20: ("teams", 3, "coop"),
    },
    "0.5.1": {
        1: ("serial", 1, "cells"),
        4: ("workers", 4, "cells"),
        8: ("workers", 8, "lazy"),
        10: ("workers", 10, "lazy"),
        20: ("workers", 10, "lazy"),
    },
    "0.5.9": {
        1: ("serial", 1, "cells"),
        4: ("workers", 3, "cells"),
        8: ("workers", 6, "open"),
        10: ("workers", 7, "open"),
        20: ("workers", 7, "open"),
    },
    "0.5.21": {
        1: ("serial", 1, "cells"),
        4: ("workers", 3, "cells"),
        8: ("workers", 6, "open"),
        10: ("workers", 7, "open"),
        20: ("workers", 8, "open"),
    },
    "0.5.25": {
        1: ("serial", 1, "cells"),
        4: ("workers", 3, "cells"),
        8: ("workers", 6, "open"),
        10: ("workers", 7, "open"),
        20: ("workers", 8, "open"),
    },
    "0.5.26": {
        1: ("serial", 1, "cells"),
        4: ("workers", 3, "open"),
        8: ("workers", 6, "open"),
        10: ("workers", 7, "open"),
        20: ("workers", 8, "open"),
    },
    "0.5.27": {
        1: ("serial", 1, "cells"),
        4: ("workers", 3, "open"),
        8: ("workers", 6, "open"),
        10: ("workers", 7, "open"),
        20: ("workers", 8, "open"),
    },
    "0.5.28": {
        1: ("serial", 1, "open"),
        4: ("workers", 3, "open"),
        8: ("workers", 6, "open"),
        10: ("workers", 7, "open"),
        20: ("workers", 8, "open"),
    },
}
PLANS["0.5.10"] = PLANS["0.5.9"]
PLANS["0.5.22"] = PLANS["0.5.21"]
PLANS["0.5.23"] = PLANS["0.5.21"]

# --------------------------------------------------------------------------- footprints (R4)
# A worker's touched bytes a full block, with the status of each
FOOTPRINT = {
    "lazy@0.5.0": (
        0.62 * 3.6e6 + 0.9e6,
        "measured+counted",
        "lazy letters' table and scratch, 38% under eager's 3.6 MB T-vector (src/parallel.rs "
        "LAZY_FROM_THREADS doc and FULL_TABLE at v0.5.1), plus the 900,000-byte output",
    ),
    "open@0.5.9": (
        4236 * 1024 + 0.9e6,
        "measured+counted",
        "Open's per-worker scratch 4,236 KiB as #692 measured natively before the diet "
        "(CHANGELOG 0.5.10), plus the output",
    ),
    "open@0.5.10": (
        1200 * 1024 + 0.9e6,
        "measured+counted",
        "1,200 KiB after the diet (#692), plus the output",
    ),
    "open@0.5.25": (
        1.352 * MIB,
        "measured",
        "W_peak 1.352 MiB, output included (worker-l3-footprint census, mirror of ~0.5.16 "
        "code, 2026-11-26); the walk's 4-lane slabs add 16 KiB",
    ),
}


def spill(n_workers, f, blocks):
    """R4: bytes spilled to DRAM by `blocks` full blocks on n workers of touched footprint f"""
    phi = max(0.0, 1.0 - m("L3_share") * m("L3") / (n_workers * f))
    return 2 * phi * f * blocks, phi


def stall(n_workers, f, blocks):
    """R4: worker CPU (ms) spent waiting on that spill, the workers sharing the bandwidth"""
    q, _ = spill(n_workers, f, blocks)
    return 1e3 * q * n_workers / m("BW")


# --------------------------------------------------------------------------- counts (R7, counted)
def raw(release, kernel):
    with gzip.open(HERE / "counts" / "raw" / f"{release}.{kernel}.tsv.gz", "rt") as fh:
        return list(csv.DictReader(fh, delimiter="\t"))


def open_blocks(release):
    return [r for r in raw(release, "ocells") if r["chain"].startswith("open")]


# --------------------------------------------------------------------------- measured inputs
def baseline():
    rows = {}
    with open(HERE / "inputs" / "baseline.tsv") as fh:
        for r in csv.DictReader(fh, delimiter="\t"):
            rows[(r["release"], int(r["threads"]))] = {
                k: (float(v) if k.endswith("_ms") else v) for k, v in r.items()
            }
    return rows


def thresholds(release):
    """R8: median 95% half-width of the wall ratio at each thread count, over the releases timed
    before `release` (only their interval widths are read)"""
    key = [int(x) for x in release.split(".")]
    widths = {t: [] for t in THREADS}
    path = ROOT / "docs/journal/2026-12-17-performance-model-proposal/releases.tsv"
    with open(path) as fh:
        for r in csv.reader(fh, delimiter="\t"):
            if r[0] == "release" or [int(x) for x in r[0].split(".")] >= key:
                continue
            lo, hi = float(r[6]), float(r[7])
            widths[int(r[2])].append((hi - lo) / 2)
    return {t: statistics.median(w) for t, w in widths.items()}


# --------------------------------------------------------------------------- R1, R2
def bounds(t, family, n, w, s, o, q=None):
    """R1's bounds (ms) for one arm; at one thread the whole decode is serial on one core"""
    if family == "serial":
        return {"serial": s + w + o}
    b = {"scanner": s, "workers": w / n, "cores": (w + s + o) / cores(t)}
    if q is not None:
        b["dram"] = 1e3 * q / m("BW")
    return b


def wall(c, b):
    return c + max(b.values())


def kappa(t, family, n, w, s, o):
    """R2: d wall / d W by finite difference"""
    b0 = bounds(t, family, n, w, s, o)
    b1 = bounds(t, family, n, w - 1.0, s, o)
    return max(b0.values()) - max(b1.values())


# --------------------------------------------------------------------------- one prediction
def predict(release, previous, t, base):
    old = base[(previous, t)]
    s, o = old["scan_ms"], old["other_ms"]
    if t == 1:
        s, o = base[(previous, 4)]["scan_ms"], 0.0  # the scanner runs inline at one thread
    w_old = old["cpu_ms"] - s - o
    f_old, n_old, k_old = PLANS[previous][t]
    f_new, n_new, k_new = PLANS[release][t]
    b_old = bounds(t, f_old, n_old, w_old, s, o)
    c = old["wall_ms"] - max(b_old.values())
    c_from = f"{previous}@{t}"
    w_new, n, note, status = w_old, n_new, "", []
    mech = MECHANISMS[release]
    w_new, c2, why, status = mech(
        t, old, base, w_old, s, o, (f_old, n_old, k_old), (f_new, n_new, k_new)
    )
    if c2 is not None:
        c, c_from = c2
    b_new = bounds(t, f_new, n_new, w_new, s, o)
    wall_new = wall(c, b_new)
    rho = wall_new / old["wall_ms"]
    cpu_new = w_new + s + o
    return {
        "release": release,
        "previous": previous,
        "threads": t,
        "plan_old": f"{f_old}/{n_old}/{k_old}",
        "plan_new": f"{f_new}/{n_new}/{k_new}",
        "wall_old_ms": old["wall_ms"],
        "c_ms": round(c, 1),
        "c_from": c_from,
        "W_old_ms": round(w_old, 1),
        "W_new_ms": round(w_new, 1),
        "S_ms": s,
        "binds_old": max(b_old, key=b_old.get),
        "binds_new": max(b_new, key=b_new.get),
        "kappa_new": round(kappa(t, f_new, n_new, w_new, s, o), 3),
        "wall_new_ms": round(wall_new, 1),
        "ratio": round(rho, 4),
        "cpu_ratio": round(cpu_new / old["cpu_ms"], 4),
        "why": why,
        "price_status": ";".join(status),
    }


def classify(rho, delta):
    bar = max(delta, m("layout_floor"))
    if rho < 1 - bar:
        return "faster"
    if rho > 1 + bar:
        return "slower"
    return "none"


# --------------------------------------------------------------------------- mechanisms
# Each takes the predecessor's measured cell and returns the new arm's worker CPU W (ms), an
# optional fixed cost c taken from another cell, a reason, and the status of the prices used.
def unchanged(t, why):
    def f(t_, old, base, w, s, o, po, pn):
        return w, None, why, ["no price: code on this path identical"]

    return f


def m_051(t, old, base, w, s, o, po, pn):
    """0.5.1: 10 lazy workers replace three teams of three at 10 and 20 threads (R6). Price:
    the lazy workers' own CPU at 8 workers in 0.5.0's run, moved to 10 workers by R4"""
    if t < 10:
        return (
            w,
            None,
            "plan and kernels unchanged at this count (WORKERS_BELOW_THREADS acts at >= 10)",
            ["none"],
        )
    lazy8 = base[("0.5.0", 8)]
    w8 = lazy8["cpu_ms"] - lazy8["scan_ms"] - lazy8["other_ms"]
    f, _, _ = FOOTPRINT["lazy@0.5.0"]
    w10 = w8 - stall(8, f, 233) + stall(10, f, 233)
    b8 = bounds(8, "workers", 8, w8, lazy8["scan_ms"], lazy8["other_ms"])
    c = lazy8["wall_ms"] - max(b8.values())
    why = (
        f"teams -> 10 lazy workers; W from 0.5.0's 8 lazy workers ({w8:.0f} ms) moved to 10 by spill "
        f"(phi {spill(8, f, 233)[1]:.2f} -> {spill(10, f, 233)[1]:.2f}); fixed cost from the workers plan at 8T"
    )
    return (
        w10,
        (c, "0.5.0@8 (workers family)"),
        why,
        ["measured i9 0.5.0 run", "footprint from code constants"],
    )


def m_0510(t, old, base, w, s, o, po, pn):
    """0.5.10: Open's per-worker scratch 4,236 -> 1,200 KiB (R4). Open runs only on lazy workers"""
    if po[2] != "open":
        return w, None, f"Open does not run here ({po[0]}/{po[2]}): the diet cannot act", ["none"]
    n = po[1]
    blocks = len(open_blocks("0.5.9"))
    fo, fn = FOOTPRINT["open@0.5.9"][0], FOOTPRINT["open@0.5.10"][0]
    d = stall(n, fo, blocks) - stall(n, fn, blocks)
    why = (
        f"{n} workers' touched footprint {n * fo / MIB:.1f} -> {n * fn / MIB:.1f} MiB against "
        f"{m('L3_share') * m('L3') / MIB:.0f} MiB effective L3: spill phi {spill(n, fo, blocks)[1]:.2f} -> "
        f"{spill(n, fn, blocks)[1]:.2f}, {d:.0f} ms of worker stall removed"
    )
    return w - d, None, why, ["footprint measured by #692", "BW measured i9"]


def m_0522(t, old, base, w, s, o, po, pn):
    """0.5.22: the raw-AVX2 RLE1 expander on every block, every path (R3)"""
    # RLE1's price on Wikidata, pre-release: A9 (RLE1 + CRC) 143.49 ms on Wikidata x4 less CRC 61.76
    # ms (2-vCPU Haswell VM, 2026-11-26 single-pass-rle1-crc), so 20.4 ms a decode; the stage cut
    # -45.1% is CI's EPYC 9V74 (run 46337139805). VM- and EPYC-priced: no i9 RLE1 price existed.
    rle1 = (143.49 - 61.76) / 4
    d = 0.451 * rle1
    why = (
        f"RLE1 is {rle1:.1f} ms of a decode (VM-priced); a 45.1% cut (EPYC-priced) saves {d:.1f} ms of "
        f"worker CPU, spread over the plan's workers"
    )
    return (
        w - d,
        None,
        why,
        ["VM-priced (Haswell 2-vCPU)", "EPYC-priced stage ratio", "MIXED MACHINES"],
    )


def m_0523(t, old, base, w, s, o, po, pn):
    """0.5.23: Open's walk over 4 lanes instead of 1-2 cursors (R5)"""
    if po[2] != "open":
        return w, None, f"Open does not run here ({po[0]}/{po[2]}): the walk cannot act", ["none"]
    blocks_old, blocks_new = open_blocks("0.5.22"), open_blocks("0.5.23")
    lat = m("L3_lat_loaded_ns")  # the edges table (4m, 456 KB mean, counted) exceeds the L2
    eff = m("lanes_busy") / 4
    before = sum(int(r["m"]) / int(r["lanes"]) for r in blocks_old)
    after = sum(int(r["m"]) / (int(r["lanes"]) * eff) for r in blocks_new)
    d = 1e-6 * lat * (before - after)
    why = (
        f"walk D = sum m = {sum(int(r['m']) for r in blocks_old):,} dependent loads (counted); chains "
        f"1-2 -> 4 lanes ({m('lanes_busy')} busy); at {lat:.1f} ns an L3 load, {d:.1f} ms of worker CPU saved"
    )
    return w - d, None, why, ["L3 latency measured i9", "lanes busy measured i9"]


def m_0526(t, old, base, w, s, o, po, pn):
    """0.5.26: three pinned workers at 4 threads take OpenCells instead of eager Cells (R6, R7)"""
    if t != 4:
        return (
            w,
            None,
            "plan and kernel unchanged at this count (the pinned-4 cell alone moved)",
            ["none"],
        )
    ref = base[("0.5.25", 8)]  # Open's own CPU on 6 workers in 0.5.25's run
    w6 = ref["cpu_ms"] - ref["scan_ms"] - ref["other_ms"]
    f = FOOTPRINT["open@0.5.25"][0]
    w3 = w6 - stall(6, f, 233) + stall(3, f, 233)
    why = (
        f"3 workers swap eager Cells for Open; Open's W from 0.5.25's 6 workers ({w6:.0f} ms), "
        f"spill phi {spill(6, f, 233)[1]:.2f} -> {spill(3, f, 233)[1]:.2f}; W {w:.0f} -> {w3:.0f} ms"
    )
    return w3, None, why, ["measured i9 0.5.25 run"]


def m_0528(t, old, base, w, s, o, po, pn):
    """0.5.28: one thread routes each block to OpenCells or Cells (R7: all 233 full blocks route
    to Open, counted on 0.5.28's own decode)"""
    if t != 1:
        return w, None, "BzReader::parallel unchanged; only the one-thread path routes", ["none"]
    ref = base[("0.5.27", 4)]  # Open's own CPU on 3 workers in 0.5.27's run
    w3 = ref["cpu_ms"] - ref["scan_ms"] - ref["other_ms"]
    f = FOOTPRINT["open@0.5.25"][0]
    w1 = w3 - stall(3, f, 233) + stall(1, f, 233)
    why = (
        f"233/233 full blocks route to Open (counted); Cells' serial W {w:.0f} ms -> Open's W {w1:.0f} ms "
        f"(0.5.27's 3 workers, no spill at 1 or 3)"
    )
    return w1, None, why, ["measured i9 0.5.27 run"]


MECHANISMS = {
    "0.5.1": m_051,
    "0.5.10": m_0510,
    "0.5.22": m_0522,
    "0.5.23": m_0523,
    "0.5.26": m_0526,
    "0.5.28": m_0528,
}
SIX = [
    ("0.5.1", "0.5.0"),
    ("0.5.10", "0.5.9"),
    ("0.5.22", "0.5.21"),
    ("0.5.23", "0.5.22"),
    ("0.5.26", "0.5.25"),
    ("0.5.28", "0.5.27"),
]


def main(cmd):
    base = baseline()
    cols = [
        "release",
        "previous",
        "threads",
        "plan_old",
        "plan_new",
        "wall_old_ms",
        "c_ms",
        "c_from",
        "W_old_ms",
        "W_new_ms",
        "S_ms",
        "binds_old",
        "binds_new",
        "kappa_new",
        "wall_new_ms",
        "ratio",
        "delta",
        "bar",
        "call",
        "cpu_ratio",
        "why",
        "price_status",
    ]
    print("\t".join(cols))
    for release, previous in SIX:
        delta = thresholds(release)
        for t in THREADS:
            p = predict(release, previous, t, base)
            p["delta"] = round(delta[t], 4)
            p["bar"] = round(max(delta[t], m("layout_floor")), 4)
            p["call"] = classify(p["ratio"], delta[t])
            print("\t".join(str(p[c]) for c in cols))


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "predict")
