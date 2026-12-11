"""Post-hoc reading of the pool-contention-combined i9 bundle (leads, not verdicts).

Usage: python3 -I readback_posthoc.py RUN_DIR_OR_SCORE_JSON
Core-ms are cycles at 4.905 GHz, matching pool-thread-counters and pool-contention-competitor
(this run has no uncounted twins; H1 worker invert effective clock is also checked from raw_runs.jsonl
when a run directory is passed).
"""

from __future__ import annotations

import json
import statistics
import sys
from pathlib import Path

GHZ_4905 = 4.905e9
ARMS = [
    "PW9Ca0nL",
    "PW9Ca0nL+cap6",
    "PW9Ca0nL+read+write",
    "PW9Ca0nL+cap6+write",
    "PCa0nL",
]


def load_inputs(target: Path) -> tuple[dict, list[dict] | None]:
    """Load score.json and, when present alongside it, raw_runs.jsonl."""
    if target.is_dir():
        score_path = target / "score.json"
        raw_path = target / "raw_runs.jsonl"
    else:
        score_path = target
        raw_path = target.parent / "raw_runs.jsonl"
    score = json.loads(score_path.read_text(encoding="utf-8"))
    raw = None
    if raw_path.is_file():
        raw = [
            json.loads(line)
            for line in raw_path.read_text(encoding="utf-8").splitlines()
            if line.strip()
        ]
    return score, raw


def main(argv: list[str]) -> int:
    """Print post-hoc tables and raw parity summary for a combined-competitor run."""
    if len(argv) != 2:
        print("usage: readback_posthoc.py RUN_DIR_OR_SCORE_JSON", file=sys.stderr)
        return 2
    score, raw = load_inputs(Path(argv[1]))
    summary = score["summary"]
    cells = summary["cells"]
    medians = summary["medians"]

    print(f"answer: {summary['answer']}")
    print("scheduled:", summary["scheduled_share"])

    print("\n--- H1 per-arm medians ---")
    for arm in ARMS:
        h1 = cells[f"{arm}:H1"]
        wall = h1["median_wall_s"]
        rd = h1["median_imc_read_bytes"]
        wr = h1["median_imc_write_bytes"]
        stall = medians[arm]["invert_dram_stall_cycles"]
        inv_cyc = medians[arm]["invert_cycles"]
        active = medians[arm]["active_decoders"]
        print(
            f"{arm:20s} wall={wall * 1e3:6.2f} ms  "
            f"imc r={rd / 1e9:.3f} w={wr / 1e9:.3f} GB  "
            f"rate r={rd / wall / 1e9:5.2f} w={wr / wall / 1e9:5.2f} tot={(rd + wr) / wall / 1e9:5.2f} GB/s  "
            f"stall={stall / GHZ_4905 * 1e3:5.1f} core-ms ({stall / 1e6:5.1f}M)  "
            f"inv_cyc={inv_cyc / GHZ_4905 * 1e3:5.1f} core-ms  active={active:.2f}"
        )

    excess = summary["default_excess"]["diff"]
    print(
        "\nE (PCa0nL - PW9Ca0nL):",
        f"{[round(x / 1e6, 2) for x in excess]} M cycles =",
        f"{[round(x / GHZ_4905 * 1e3, 1) for x in excess]} core-ms",
    )

    dm = summary["default_mechanism"]
    base_dm = dm["offcore_l3_miss_demand_rd"][1]
    def_dm = dm["offcore_l3_miss_demand_rd"][0]
    def_extra_kb = (def_dm - base_dm) / 1e3
    print(
        f"default demand L3 miss: {def_dm / 1e3:.1f} vs {base_dm / 1e3:.1f} KB/blk "
        f"(+{def_extra_kb:.1f} KB, x{dm['offcore_l3_miss_demand_rd'][2][0]:.2f}), "
        f"stall/extra-KB={excess[0] / 1e6 / def_extra_kb:.2f}M cyc; "
        f"pf=x{dm['l2_pf_miss'][2][0]:.3f} {[round(x, 3) for x in dm['l2_pf_miss'][2][1:]]}"
    )

    print("\n--- Aggressor arms ---")
    for key, arm_data in summary["arms"].items():
        diff = arm_data["dram_stall_diff"]
        dm_kb = arm_data["invert_offcore_l3_miss_demand_rd_per_block"][0] / 1e3
        extra_kb = (arm_data["invert_offcore_l3_miss_demand_rd_per_block"][0] - base_dm) / 1e3
        pf = arm_data["invert_l2_pf_miss_per_block"][2]
        print(
            f"{key:11s} {arm_data['outcome']:10s} flags={arm_data['flags']}  "
            f"diff={[round(x / GHZ_4905 * 1e3, 1) for x in diff]} core-ms "
            f"({arm_data['share_of_default'] * 100:.1f}% E)  "
            f"dm={dm_kb:.1f} KB/blk (+{extra_kb:.1f}, {arm_data['demand_miss_excess_share'] * 100:.1f}% def exc)  "
            f"stall/extra-KB={diff[0] / 1e6 / extra_kb:.2f}M  "
            f"pf={[round(x, 3) for x in pf]}  sig={arm_data['signatures']}  "
            f"llc={ {k: round(v, 4) for k, v in arm_data['component_llc_miss_shares'].items()} }"
        )

    print("\n--- Frozen contrasts ---")
    for key, con in summary["contrasts"].items():
        diff = con["dram_stall_diff"]
        extra = {
            k: [round(x, 3) for x in v]
            for k, v in con.items()
            if k not in ("dram_stall_diff", "class")
        }
        print(
            f"{key:26s} {con['class']:5s}  "
            f"{[round(x / 1e6, 2) for x in diff]} M cyc = "
            f"{[round(x / GHZ_4905 * 1e3, 1) for x in diff]} core-ms  {extra}"
        )

    print("\n--- IMC write excess share of default ---")
    base_w = cells["PW9Ca0nL:H1"]["median_imc_write_bytes"]
    def_w = cells["PCa0nL:H1"]["median_imc_write_bytes"]
    for arm in ARMS[1:4]:
        arm_w = cells[f"{arm}:H1"]["median_imc_write_bytes"]
        print(
            f"{arm:20s} write={arm_w / 1e9:.3f} GB  "
            f"excess={(arm_w - base_w) / 1e9:.3f} GB  "
            f"share_of_default={(arm_w - base_w) / (def_w - base_w):.2f}"
        )

    if raw is not None:
        print("\n--- Raw parity & H1 worker breakdown ---")
        rcs = sorted({r["rc"] for r in raw})
        hashes = sorted({r["child"]["hash"] for r in raw})
        outs = sorted({r["child"]["out"] for r in raw})
        blocks = sorted({r["child"]["blocks"] for r in raw})
        print(f"runs={len(raw)} rcs={rcs} blocks={blocks} out={outs} hashes={hashes}")
        base_inv = medians["PW9Ca0nL"]["invert_cycles"]
        base_st = medians["PW9Ca0nL"]["invert_dram_stall_cycles"]
        for arm in ARMS:
            rows = [r for r in raw if r["pass"] == "H1" and r["arm"] == arm]
            eff_ghz = statistics.median(
                sum(
                    t["parts"]["invert"]["values"][0]
                    for t in r["child"]["parts"]["threads"]
                    if t["name"].startswith("pool-")
                )
                / sum(
                    t["parts"]["invert"]["running"]
                    for t in r["child"]["parts"]["threads"]
                    if t["name"].startswith("pool-")
                )
                for r in rows
            )
            front_cms = (
                statistics.median(
                    sum(
                        t["parts"]["front"]["values"][0]
                        for t in r["child"]["parts"]["threads"]
                        if t["name"].startswith("pool-")
                    )
                    for r in rows
                )
                / GHZ_4905
                * 1e3
            )
            dc = (medians[arm]["invert_cycles"] - base_inv) / GHZ_4905 * 1e3
            ds = (medians[arm]["invert_dram_stall_cycles"] - base_st) / GHZ_4905 * 1e3
            share = f"{ds / dc:.2f}" if dc else "-"
            print(
                f"{arm:20s} eff_GHz={eff_ghz:.3f}  front={front_cms:5.1f} core-ms  "
                f"d_inv_cyc={dc:+6.1f}  d_dram_stall={ds:+5.1f}  stall/d_inv_cyc={share}"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
