#!/usr/bin/env python3
"""Extract the release-profile price overlay for `plan.py` from held i9 evidence.

`calibrate_i9.py` builds the historical stage table (stage-counters-i9, built at 0.5.33).
This script builds `results/release-prices.json`: only what later evidence establishes for
the shipped 0.5.35 decoder, each value with its source and status. It runs no benchmark.

    python3 research/cost-map/calibrate_release.py            # rewrite the JSON
    python3 research/cost-map/calibrate_release.py --check    # fail if it would change

Needs `origin/evidence` (`git fetch origin evidence`).
"""
from __future__ import annotations

import argparse
import io
import json
import re
import statistics
import subprocess
import sys
import tarfile
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = HERE / "results" / "release-prices.json"

STAGE_BUNDLE = "stage-counters-i9/run-20261219T092751Z.tar.gz"
PARFUSED_BUNDLE = "par-fused-i9/run-20261219T211146Z.tar.gz"
WKSTACK_BUNDLE = "worker-kernel-stack-i9/run-20261219T230725Z.tar.gz"
SSTAR_BUNDLE = "factorial-sstar-confirm-i9/run-20261221T115748Z.tar.gz"
LONGVISIT_BUNDLE = "long-visit-pmu-i9/run-20261223T001034Z.tar.gz"
DIRECT_X4 = "bench/release-decode-parallel-x4/20261222T134050Z-6fc11bc3e203/evidence.tar.gz"
INMEM = "bench/release-in-memory/2026-12-22-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.35/cells.json"
SCALING = "bench/release-scaling/2026-12-22-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.35/runs.jsonl"
BANDTIME = "research/explorations/psi-closure-decay/shipped-bands/bandtime-distinct.txt"

X4_OUT_BYTES = 838_800_784

# Matched 4 KiB first-touch measurement (bench-contended-first-touch-i9 at 4ec4a8a9d54f, #3906),
# recorded beside the 1-thread price and NOT fitted into the model: plan.py still prices first touch
# from `first_touch` above. Numbers are the committed readback (score.txt, extras.txt) for one
# corpus (Wikidata x1 block lengths x4, 204,777 pages), 4 KiB pages, THP off, kernel 6.8.0-57,
# decode-paced writers (4,500 ns of spin per page), shared mapping. No universal floor is claimed.
FIRST_TOUCH_MATCHED = {
    "source": "research/explorations/contended-first-touch/readback/{score,extras}.txt; "
    "docs/journal/2026-12-23-contended-first-touch.md",
    "pin": "4ec4a8a9d54f55b70a46588425b4cca259a730f9 (v0.5.35 sources de62367f42d7)",
    "status": "measured, descriptive; not a fitted coefficient; i9-10900K, 4 KiB pages, THP madvise (held off), paced",
    "single_worker": {
        "kernel_cycles_per_page": 3725,
        "copy_cycles_per_page_fresh": 1013,
        "copy_cycles_per_page_populated": 1379,
        "ghz": 5.29,
        "note": "spin removed from user cycles; the unpaced W=1 kappa is 3,511 and the decoder-derived "
        "1-thread price is 3,049 (+892 user); the micro's kappa runs 13% above the latter, cause not measured",
    },
    "ten_workers": {
        "kernel_cycles_per_page": 4270,
        "copy_cycles_per_page_fresh": 1053,
        "copy_cycles_per_page_populated": 2133,
        "ghz": 4.90,
        "kappa_ratio_paced_w10_over_w1": 1.144,
    },
    "co_running_increment_ms": {
        "range": [2.4, 3.2],
        "basis": "fresh page 4,738 -> 5,323 cycles (+12%) over 204,777 pages at 4.90 GHz, ten-way: "
        "2.4 ms; 3.2 ms holding the populated baseline at its one-worker cost",
        "rule_E_ms": -0.5,
        "rule_E_interval90_ms": [-0.8, -0.0],
        "caveat": "the rule's E subtracts a populated baseline whose copy is itself ~750 cycles dearer at "
        "ten workers (read-for-ownership, 8.0 vs 5.2 KiB DRAM per page), so E hides most of the rise",
    },
    "critical_path_ms": {"first_touch_F_w10_paced": 12.5, "share_of_fresh_call": 0.087,
                         "fresh_call_ms": 143.6},
    "unnamed_residual": {
        "kernel_cycles_above_faults_x_kappa_M": 239,
        "cpu_ms": 49,
        "wall_ms_ten_way": 4.9,
        "extra_faults": 13666,
        "extra_faults_ms_ten_way": 1.2,
        "note": "an inference (cycles above faults x the micro's kappa); no kernel profile (kptr_restrict 1)",
    },
    "bound_ms": {"F_plus_A": 17.3, "with_extra_faults": 18.5},
    "not_measured": ["kernel profile", "huge pages / multi-size THP", "kept-buffer arm", "eight-worker in-situ cell"],
}
WIKIDATA_M_X1 = 26_567_581


def evidence(bundle: str) -> tarfile.TarFile:
    raw = subprocess.check_output(["git", "show", f"origin/evidence:{bundle}"], cwd=ROOT)
    return tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz")


def member(tf: tarfile.TarFile, suffix: str) -> str:
    names = [n for n in tf.getnames() if n.endswith(suffix)]
    if len(names) != 1:
        raise SystemExit(f"expected one member ending {suffix!r}, found {names}")
    return tf.extractfile(names[0]).read().decode()



def release_boundary() -> dict[str, Any]:
    """Cost of freeing the decoded Vec inside the stage-counter timer.

    `harness/stage_counters.rs` moves the output out of the timed block only on rep 0 (which
    hashes it); on every later rep it is dropped before `t0.elapsed()`, so the measured
    1t and 10t_direct walls, and main-thread `other_overhead`, include the release.
    """
    out: dict[str, Any] = {}
    with evidence(STAGE_BUNDLE) as tf:
        for mode in ("1t", "10t_direct"):
            first_wall, later_wall, first_ovh, later_ovh = [], [], [], []
            for pas in ("core", "td_l1a", "td_l1b"):
                text = member(tf, f"stage_counters/default-{mode}-{pas}.jsonl")
                for i, line in enumerate(l for l in text.splitlines() if l.strip()):
                    rec = json.loads(line)
                    ovh = rec["perf"]["roles"]["main"]["stages"]["other_overhead"]["ns"] / 1e6
                    (first_wall if i == 0 else later_wall).append(rec["wall_s"] * 1e3)
                    (first_ovh if i == 0 else later_ovh).append(ovh)
            release = statistics.median(later_ovh) - statistics.median(first_ovh)
            wall = statistics.median(later_wall)
            out[mode] = {
                "release_ms_x4": round(release, 3),
                "wall_with_release_ms_x4": round(wall, 3),
                "wall_call_only_ms_x4": round(wall - release, 3),
                "rep0_wall_ms_x4": round(statistics.median(first_wall), 3),
            }
    return out


def par_fused_stages() -> dict[str, Any]:
    """Per-stage CPU ms measured on the par_fused route itself (pre worker-kernel-stack)."""
    with evidence(PARFUSED_BUNDLE) as tf:
        doc = json.loads(member(tf, "plan_comparison.json"))
    s = doc["stages"]["default"]["10t_par_fused"]
    wall = doc["ab"]["default"]["modes"]["10t_par_fused"]["wall_ms_med"]
    total = sum(v["ms_med"] for v in s["stages"].values())
    return {
        "pin": "a736fc3105f045d0b902542cc90d775846b7c2d4",
        "stage_cpu_ms_x4": {k: round(v["ms_med"], 3) for k, v in s["stages"].items() if v["ms_med"] > 0},
        "wall_ms_x4": wall,
        "tail_factor": round(wall / (total / 10.0), 4),
    }


def long_visit() -> dict[str, Any]:
    with evidence(LONGVISIT_BUNDLE) as tf:
        text = member(tf, "score.txt")
        commit = member(tf, "commit.txt").strip()
    cells: dict[str, dict[str, float]] = {}
    for block in re.split(r"^== ", text, flags=re.M)[1:]:
        head, _, body = block.partition("\n")
        m = re.match(r"default / (\w+): V=(\d+)", head)
        if not m:
            continue
        vals = dict(re.findall(r"^\s{3}(\w+)\s+(-?[\d.]+)\s*$", body, flags=re.M))
        cells[m.group(1)] = {
            "visits": int(m.group(2)),
            "ns_per_visit_interleaved": float(vals["ns_pv"]),
            "ns_per_visit_cycles": float(vals["ns_cyc"]),
            "cycles_per_visit": float(vals["cyc_pv"]),
            "ghz": float(vals["ghz"]),
            "kernel_cycles_per_page": float(vals["kcyc_page"]),
        }
    return {"pin": commit, "cells": cells}


def sstar_walls() -> dict[str, Any]:
    with evidence(SSTAR_BUNDLE) as tf:
        rows = [json.loads(l) for l in member(tf, "timings.jsonl").splitlines() if l.strip()]
        commit = member(tf, "commit.txt").strip()
    out: dict[str, Any] = {"pin": commit}
    for cell in ("wikidata_x4_10t", "wikidata_x1_1t"):
        for arm, key in (("base", "worker_kernel_stack"), ("cand", "sstar")):
            vals = [r[arm]["wall_ms"] for r in rows if r["build"] == "default" and r["cell"] == cell]
            out[f"{cell}_{key}_ms"] = round(statistics.median(vals), 3)
    return out


def wk_stack_arms() -> dict[str, Any]:
    with evidence(WKSTACK_BUNDLE) as tf:
        doc = json.loads(member(tf, "summary.json"))
    cell = doc["builds"]["default"]["10t_par_fused"]
    return {
        arm: {"ratio": v["ratio"], "ci95": v["ci95"], "registered_prediction": v["pred_ratio"]}
        for arm, v in cell.items()
        if arm != "pf_base"
    }


def direct_x4_release() -> dict[str, float]:
    with tarfile.open(ROOT / DIRECT_X4, mode="r:gz") as tf:
        rows = [json.loads(l) for l in member(tf, "/recorded/runs.jsonl").splitlines() if l.strip()]
    api = {"0.5.35": [], "0.5.34": []}
    for r in rows:
        if r["corpus"] != "wikidata-x4" or r["threads"] != 10:
            continue
        api["0.5.34" if "v0.5.34" in r["arm"] else "0.5.35"].append(r["api_s"] * 1e3)
    return {ver: round(statistics.median(v), 3) for ver, v in api.items()}


def release_in_memory(arm: str) -> float:
    for r in json.loads((ROOT / INMEM).read_text()):
        if r["corpus"] == "wikidata-x4" and r["threads"] == 10:
            return round(X4_OUT_BYTES / (r["mbps"][arm] * 1e6) * 1e3, 3)
    raise SystemExit("no wikidata-x4 10T cell")


def bzreader_x1_1t() -> float:
    """0.5.35 BzReader::new on wikidata x1 at 1 thread (release-scaling `mibz2` arm)."""
    rows = [json.loads(l) for l in (ROOT / SCALING).read_text().splitlines() if l.strip()]
    vals = [r["wall"] * 1e3 for r in rows if r["arm"] == "mibz2" and r["threads"] == 1 and r["corpus"] == "wikidata"]
    return round(statistics.median(vals), 3)


def band_marginals() -> dict[str, Any]:
    """ns per removed band, shipped wire_fwd_edges with and without continuation merging (VM)."""
    text = (ROOT / BANDTIME).read_text()
    rows = int(re.search(r"rows (\d+)", text).group(1))
    a, b = float(re.search(r"orig_ns_per_row ([\d.]+)", text).group(1)), float(
        re.search(r"merged_ns_per_row ([\d.]+)", text).group(1)
    )
    bands_a, bands_b = map(int, re.search(r"bands (\d+) -> (\d+)", text).groups())
    distinct = (a - b) * rows / (bands_a - bands_b)
    # Wikidata timings are recorded as text in shipped-bands/README.md (two runs)
    wd = [(x - y) * WIKIDATA_M_X1 / (827_858 - 613_864) for x, y in ((0.2446, 0.2122), (0.2215, 0.1933))]
    return {
        "wikidata_ns": [round(min(wd), 2), round(max(wd), 2)],
        "distinct_ns": round(distinct, 2),
        "machine": "VM, one pinned core, warm; not an i9 calibration",
    }


def build() -> dict[str, Any]:
    lv = long_visit()
    x1 = lv["cells"]["x1"]
    bands = band_marginals()
    return {
        "schema": 1,
        "release": "0.5.35",
        "release_commit": "de62367f42d7912b58bc93cbffe32e556aa2a11a",
        "release_boundary": {"source": f"origin/evidence:{STAGE_BUNDLE}", **release_boundary()},
        "par_fused_stages": {"source": f"origin/evidence:{PARFUSED_BUNDLE}", **par_fused_stages()},
        "long_visit": {
            "source": f"origin/evidence:{LONGVISIT_BUNDLE} score.txt (#3877)",
            "status": "measured (i9, 1 thread, warm, Track P spell_codes_fast, 0.5.35 build)",
            "ns_1t": x1["ns_per_visit_interleaved"],
            "ns_range_1t": sorted([min(c["ns_per_visit_interleaved"] for c in lv["cells"].values()),
                                   max(c["ns_per_visit_cycles"] for c in lv["cells"].values())]),
            "ghz": x1["ghz"],
            "pin": lv["pin"],
            "cells": lv["cells"],
        },
        "first_touch": {
            "source": "docs/journal/2026-12-22-long-visit-residual.md Round 4 (same bundle)",
            "status": "measured at 1 thread (decoder-derived); matched 10-worker measurement in "
            "first_touch_matched (descriptive; the model above is unchanged by it)",
            "kernel_cycles_per_page": x1["kernel_cycles_per_page"],
            "user_cycles_per_page": 892,  # x1 fresh minus warm (journal table)
            "page_bytes": 4096,
        },
        "first_touch_matched": FIRST_TOUCH_MATCHED,
        "wiring": {
            "source": "docs/journal/2026-12-19-worker-kernel-stack.md (pf_r7a); "
            "docs/journal/2026-12-22-psi-closure-decay.md §7-§8 (#3878)",
            "status": "provisional",
            "price_ratio": 0.65,
            "price_ratio_range": [0.65, 1.0],
            "price_ratio_basis": "paper estimate for wire-branchless (0.453 -> 0.294 ns/row); "
            "the i9 arm pf_r7a is consistent with it but does not resolve it",
            "band_ns": round(sum(bands["wikidata_ns"]) / 2, 2),
            "band_ns_range": [bands["wikidata_ns"][0], bands["distinct_ns"]],
            "band_vm": bands,
        },
        "i9_arms_0535_members": {
            "source": f"origin/evidence:{WKSTACK_BUNDLE} summary.json (default, 10t_par_fused)",
            **wk_stack_arms(),
        },
        "boundaries": {
            "decode_parallel_x4_10t": {
                "ms": direct_x4_release()["0.5.35"],
                "ms_0534": direct_x4_release()["0.5.34"],
                "what": "public call, fresh output, excluding its release; median api_s",
                "source": DIRECT_X4,
            },
            "par_fused_engine_x4_10t": {
                "ms": sstar_walls()["wikidata_x4_10t_sstar_ms"],
                "what": "S* engine decode_into (recycled buffers), same composition as parallel_in_memory",
                "source": f"origin/evidence:{SSTAR_BUNDLE}",
            },
            "par_fused_engine_x1_1t": {
                "ms": sstar_walls()["wikidata_x1_1t_sstar_ms"],
                "what": "S* engine at 1 thread, Wikidata x1",
                "source": f"origin/evidence:{SSTAR_BUNDLE}",
            },
            "parallel_in_memory_lent_x4_10t": {
                "ms": release_in_memory("inmem_lent"),
                "what": "public lent reader over in-memory input, every byte hashed on delivery",
                "source": INMEM,
            },
            "stream_lent_x4_10t": {
                "ms": release_in_memory("mem_lent"),
                "what": "BzReader::parallel (streaming) over in-memory input, lent, every byte hashed",
                "source": INMEM,
            },
            "bzreader_x1_1t": {
                "ms": bzreader_x1_1t(),
                "what": "BzReader::new on wikidata x1, 1 thread, whole process",
                "source": SCALING,
            },
        },
        "sstar_vs_stack": sstar_walls(),
        "reuse_saving": {
            "what": "later-call decode_parallel saving from a kept output buffer (first touch avoided)",
            "output_reuse_ms": 14.5,
            "output_reuse_source": "docs/journal/2026-12-22-output-reuse-i9-design.md (#3892)",
            "decode_into_ms": round(138.2 - 116.9, 1),
            "decode_into_source": "docs/journal/2026-12-23-decode-into-readback.md (#3903)",
        },
    }


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    args = ap.parse_args()
    text = json.dumps(build(), indent=2) + "\n"
    if args.check:
        if OUT.read_text() != text:
            sys.exit("release-prices.json is out of date; rerun calibrate_release.py")
        return
    OUT.write_text(text)
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
