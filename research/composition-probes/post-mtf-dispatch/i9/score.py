"""Price the complete 10-thread comparison. Refuse incomplete or mixed evidence."""
from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
import re
from statistics import mean, median, stdev

import build
from build import require
import coop_measure as measure
import cooperative as coop

# Canonical output column of v5/clock.rs. Wikidata also verifies the full
# four copies (0x0bb184f44d120804) before printing its canonical hash.
HASH = dict(wikidata="a8830caee5c511a6", text="826eacf18008d332",
            pattern="7a63ce698ad422c9", runs="0836604d6a8dbb0b",
            records="c0438d80f5ae7ca5", random="e5b9c8cd76497abb")
N = 144


def paired(x, y):
    """Every round, no trimming. Also cluster by complete order cycles."""
    require(len(x) == len(y) == N, "incomplete pair series")
    logs = [math.log(a / b) for a, b in zip(x, y)]
    mu = mean(logs)
    cycles = [mean(logs[i:i + 12]) for i in range(0, N, 12)]
    # Two-sided 95%, t(143) and t(11), rounded up. Require the wider one.
    half = 1.977 * stdev(logs) / math.sqrt(N)
    cycle = 2.202 * stdev(cycles) / math.sqrt(len(cycles))
    width = max(half, cycle)
    return dict(ratio=math.exp(mu), lo=math.exp(mu - width), hi=math.exp(mu + width),
                round_log_half=half, cycle_log_half=cycle,
                wins=sum(v < 0 for v in logs))


def audit_machine(m, plan, pin):
    spec = plan["measure"]
    require(m["host"] == "louis-3xs" and m["machine"] == "x86_64", "wrong workstation")
    require(m["env"]["cores"] == 10 and len(m["env"]["cpus_allowed"]) == 20, "core set")
    require(m["files"] == spec["files"] and m["executables"] == spec["builds"], "digest")
    item = m["env"]["post_mtf_build"]
    require(item["rustc"] == build.TOOLCHAIN and item["pin"] == pin, "mixed arm identity")
    require(re.fullmatch("[0-9a-f]{64}", item["ab"]), "ab")
    require(set(item["arms"]) == set(build.ARMS), "missing build receipt")
    for arm, receipt in item["arms"].items():
        layout, features, flags = build.specification(arm)
        require(receipt["layout"] == layout and receipt["flags"] == sorted(flags), arm)
        require(receipt["rustflags"] == build.screen.BUILDS[layout], arm)
        require(receipt["features"] == features, arm)
        require(re.fullmatch("[0-9a-f]{64}", receipt["sha256"]), arm)
        functions = receipt["function_disassembly_sha256_16"]
        require("find_blocks_avx2_stride2" in functions and "front_avx2_u8" in functions, arm)
        require(("dispatch::try_sparse" in functions) == arm.endswith("_route"), arm)
        require(receipt["details"]["avx512_regs"] == 0, arm)
        for symbol, flag in (("find_blocks_avx2_stride2", "M"), ("retained-ranks", "R"),
                             ("eliminate_narrow_bm8_avx2", "B"),
                             ("clmul_update_clean_rle1_v6_avx2", "S")):
            want = "present" if flag in flags else "absent"
            require(receipt["details"]["sym:" + symbol].startswith(want), (arm, symbol))
    require(len({b["sha256"] for b in item["arms"].values()}) == len(build.ARMS), "duplicate binary")


def decide(cells):
    weak = []
    clear = retained = repaired = True
    for layout, by_file in cells.items():
        for name, row in by_file.items():
            tag = layout + "/" + name
            if row["rss_over_base"] > 1.10:
                weak.append(tag + "/peak RSS")
            base, star = row["route_over_base"], row["route_over_star"]
            if name == "wikidata":
                if base["hi"] >= 1:
                    weak.append(tag + "/no clear gain over matched base")
                clear &= star["ratio"] <= 0.990 and star["hi"] < 1
                retained &= star["ratio"] <= 1.010 and star["hi"] <= 1.015
            else:
                for control, ratio in (("base", base), ("star", star)):
                    if ratio["ratio"] > 1.015:
                        weak.append(tag + "/over " + control)
                    if name in ("pattern", "runs"):
                        repaired &= ratio["ratio"] < 1 and ratio["hi"] <= 1.015
    if not (clear or (retained and repaired)):
        weak.append("neither joint Wikidata criterion met")
    return dict(verdict="HOLD" if weak else "PASS", failures=weak,
                clear=clear, retained=retained, repaired=repaired)


def price(samples):
    by_id = {}
    for s in samples:
        name = Path(s["file"]).stem
        require(s["hash"] == HASH[name], (name, "output"))
        require(s["threads"] == 10 and s["termination"] == "success" and not s["err"], name)
        require(isinstance(s["rss_kb"], int) and s["rss_kb"] > 0, "invalid RSS")
        arm, child = s["arm"].split("@")
        require(arm in build.ARMS and child == build.CHILD, arm)
        key = name, arm, s["round"]
        require(key not in by_id, f"duplicate {key}")
        by_id[key] = s
    require(len(by_id) == len(HASH) * len(build.ARMS) * N, "sample count")
    cells = {}
    for prefix, layout in build.LAYOUT.items():
        cells[layout] = {}
        for name in HASH:
            series = {a: [by_id[name, prefix + "_" + a, i] for i in range(N)]
                      for a in ("base", "star", "route")}
            wall = {a: [r["wall"] for r in rows] for a, rows in series.items()}
            peak = {a: max(r["rss_kb"] for r in rows) for a, rows in series.items()}
            cells[layout][name] = dict(
                median_ms={a: median(times) * 1000 for a, times in wall.items()},
                peak_kib=peak, rss_over_base=peak["route"] / peak["base"],
                rss_over_star=peak["route"] / peak["star"],
                star_over_base=paired(wall["star"], wall["base"]),
                route_over_base=paired(wall["route"], wall["base"]),
                route_over_star=paired(wall["route"], wall["star"]))
    return dict(**decide(cells), rounds=N, samples=len(samples), cells=cells)


def score(directory, pin):
    plan = json.loads(build.PLAN.read_text())
    coop.validate(plan)
    build.validate_sources(plan)
    saved = json.loads((directory / "plan.json").read_text())
    require(saved == plan, "plan drift")
    identity = json.loads((directory / "identity.json").read_text())
    require(identity["pin"] == pin and re.fullmatch("[a-f0-9]{40}", pin), "wrong head")
    done = json.loads((directory / "completeness.json").read_text())
    require(done["completeness"] == "final" and done["registration"] == coop.registration_digest(plan),
            "partial or mixed evidence")
    records = coop.verify(directory, plan, identity)
    for r in records:
        audit_machine(r["machine"], plan, pin)
    samples = measure.verify_grid(plan, records)
    return dict(**price(samples), pin=pin, registration=identity["registration"],
                effort_seconds=sum(r["effort_seconds"] for r in records),
                build=records[0]["machine"]["env"]["post_mtf_build"])


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("directory", type=Path)
    ap.add_argument("--pin", required=True)
    opts = ap.parse_args()
    print(json.dumps(score(opts.directory, opts.pin), indent=2))
