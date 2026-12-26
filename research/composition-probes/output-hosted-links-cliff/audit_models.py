#!/usr/bin/env python3
"""Cross-model quantitative contradiction audit for 0.5.38 Wikidata x4 decode_parallel.

Reads exact pinned numbers from:
- fresh-output-pay-once (396adb69)
- compressed-front-end (e1a43808)
- uc-intermediate (b95d013c)
- whole-call-pricing-0538 (14d8ed5d)
- PR #4111 (strip-constructor-lb64-i9)
- archived i9 bundles via data/i9-observations.json

Emits JSON + formatted Markdown report documenting exact reconciliations and contradictions.
"""
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]


def git_show(ref_path: str) -> str:
    return subprocess.check_output(["git", "show", ref_path], cwd=ROOT, text=True)


def main() -> None:
    i9 = json.loads(
        git_show(
            "origin/claude/loving-goodall-dg1hv3:"
            "research/composition-probes/fresh-output-pay-once/data/i9-observations.json"
        )
    )
    wcp_pareto = json.loads(
        git_show(
            "origin/research/whole-call-pricing-0538:"
            "research/composition-probes/whole-call-pricing-0538/results/pareto.json"
        )
    )
    wcp_cal = json.loads(
        git_show(
            "origin/research/whole-call-pricing-0538:"
            "research/composition-probes/whole-call-pricing-0538/results/calibration.json"
        )
    )

    out = {"reconciliations": {}, "contradictions": {}, "inputs": {}}

    # 1. Core-ms budget reconciliation (0.5.38 x4, 10 workers, 932 Open blocks, ~4.89 GHz)
    freq_ghz = 4.89
    open_blocks_x4 = 932
    api_ms_0538 = 125.77
    target_ms = 83.88
    proc_core_ms_0538 = 1314.0
    free_core_ms_est = 45.0  # decode-into: 38-45 ms outside the call
    api_core_ms_0538 = api_ms_0538 * 10.0

    # compressed-front-end FACTS.md cycles/block (Open blocks)
    cfe_cyc = {
        "huffman_all": 616_000,
        "front": 801_000,
        "nodes_elim_seal": 853_000,
        "wiring_10w": 270_000,
        "chase_10w": 787_000,
    }
    cfe_sum_cyc = sum(cfe_cyc.values())
    cfe_core_ms = open_blocks_x4 * cfe_sum_cyc / (freq_ghz * 1e6)

    # uc-intermediate MODEL.md x1 ms budget (0.5.38 estimate)
    uc_x1_ms = {
        "magic_scan": 3.6,
        "scan_huffman": 38.55,
        "mtf_pass1_after_3940": 42.0,
        "arena": 9.8,
        "eliminate": 21.4,
        "seal": 10.8,
        "wiring": 20.42,
        "edited_length_tape": 4.0,
        "chase": 29.2,
        "spelling_per_event": 31.5,
        "first_touch": 70.2,
        "crc_rle1_stores": 12.75 + 3.63 + 3.56,
        "fallback_other": 7.0,
    }
    uc_x1_total = sum(uc_x1_ms.values())
    uc_x4_core_ms = uc_x1_total * 4.0
    uc_x4_at_0385 = uc_x1_total * 0.385

    # PR #4111 plan+finish U total (wiki-D, x1)
    pr4111_u_x1 = 883_458_915
    pr4111_plan_finish_core_ms_x4 = 4.0 * pr4111_u_x1 / (freq_ghz * 1e6)
    pr4111_share = pr4111_plan_finish_core_ms_x4 / api_core_ms_0538

    # front-ranks #3940 empirical conversion (core-ms -> api_ms)
    fr_conversions = {}
    for corpus in ("wikidata-b1", "wikidata-b2", "wikidata-b4", "wikidata", "wikidata-x4", "wikidata-x8", "wikidata-distinct"):
        b = i9["front-ranks"][f"{corpus}|base"]
        r = i9["front-ranks"][f"{corpus}|ranks"]
        d_api = (r["api_s"] - b["api_s"]) * 1e3
        d_cpu = (r["cpu"] - b["cpu"]) * 1e3
        fr_conversions[corpus] = {
            "d_api_ms": round(d_api, 3),
            "d_cpu_core_ms": round(d_cpu, 3),
            "ms_per_core_ms": round(d_api / d_cpu, 4),
        }

    # first-touch insitu-8 vs insitu-10
    ft8 = i9["first_touch"]["insitu-8"]
    ft10 = i9["first_touch"]["insitu-10"]
    imc_8_reads_gb = ft8["uncore_imc/data_reads/"] * (1024**2) / 1e9
    imc_8_writes_gb = ft8["uncore_imc/data_writes/"] * (1024**2) / 1e9
    imc_10_reads_gb = ft10["uncore_imc/data_reads/"] * (1024**2) / 1e9
    imc_10_writes_gb = ft10["uncore_imc/data_writes/"] * (1024**2) / 1e9

    # pool-1.txt DRAM line deltas (fresh-output-pay-once)
    # shipped: scratch DRAM 11883, written back 26224, output L3 23
    # links-hosted: scratch DRAM 9182, written back 23382, output L3 5659
    # links-hosted-early: scratch DRAM 8429, written back 22490, output L3 5186
    def lines_to_gb(lines: float) -> float:
        return lines * 64.0 * open_blocks_x4 / 1e9

    lh_r_gb = lines_to_gb(11883 - 9182)
    lh_w_gb = lines_to_gb(26224 - 23382)
    lhe_r_gb = lines_to_gb(11883 - 8429)
    lhe_w_gb = lines_to_gb(26224 - 22490)

    out["reconciliations"] = {
        "api_core_ms_0538_x4": api_core_ms_0538,
        "proc_core_ms_0538_x4": proc_core_ms_0538,
        "cfe_modeled_core_ms_x4": round(cfe_core_ms, 1),
        "cfe_share_of_api_core_ms": round(cfe_core_ms / api_core_ms_0538, 3),
        "cfe_unmodeled_core_ms_x4": round(api_core_ms_0538 - cfe_core_ms, 1),
        "uc_x1_total_ms": round(uc_x1_total, 2),
        "uc_x4_core_ms": round(uc_x4_core_ms, 1),
        "uc_x4_wall_at_0385": round(uc_x4_at_0385, 2),
        "uc_implied_factor_to_125_77": round(api_ms_0538 / uc_x1_total, 4),
        "pr4111_plan_finish_core_ms_x4": round(pr4111_plan_finish_core_ms_x4, 1),
        "pr4111_share_of_api_core_ms": round(pr4111_share, 3),
        "front_ranks_3940_conversion": fr_conversions,
        "first_touch_insitu_10_vs_8": {
            "insitu_10_reads_gb": round(imc_10_reads_gb, 3),
            "insitu_10_writes_gb": round(imc_10_writes_gb, 3),
            "insitu_10_total_gb": round(imc_10_reads_gb + imc_10_writes_gb, 3),
            "insitu_8_reads_gb": round(imc_8_reads_gb, 3),
            "insitu_8_writes_gb": round(imc_8_writes_gb, 3),
            "insitu_8_total_gb": round(imc_8_reads_gb + imc_8_writes_gb, 3),
            "delta_10_minus_8_reads_gb": round(imc_10_reads_gb - imc_8_reads_gb, 3),
            "delta_10_minus_8_total_gb": round((imc_10_reads_gb + imc_10_writes_gb) - (imc_8_reads_gb + imc_8_writes_gb), 3),
            "insitu_10_minus_8_cycles_k_M": round((ft10["cycles:k"] - ft8["cycles:k"]) / 1e6, 2),
            "insitu_10_minus_8_stall_mem_M": round((ft10["stall_mem"] - ft8["stall_mem"]) / 1e6, 2),
            "insitu_10_minus_8_l2rq_all_rfo_M": round((ft10["l2rq_all_rfo"] - ft8["l2rq_all_rfo"]) / 1e6, 2),
        },
        "pool_1_links_hosted_dram": {
            "links_hosted_saved_reads_gb": round(lh_r_gb, 3),
            "links_hosted_saved_wb_gb": round(lh_w_gb, 3),
            "links_hosted_saved_total_gb": round(lh_r_gb + lh_w_gb, 3),
            "links_hosted_e2_cap_saved_ms_at_25_45gbs": round((lh_r_gb + lh_w_gb) / 25.45 * 1000, 2),
            "links_hosted_early_saved_reads_gb": round(lhe_r_gb, 3),
            "links_hosted_early_saved_wb_gb": round(lhe_w_gb, 3),
            "links_hosted_early_saved_total_gb": round(lhe_r_gb + lhe_w_gb, 3),
            "links_hosted_early_e2_cap_saved_ms_at_25_45gbs": round((lhe_r_gb + lhe_w_gb) / 25.45 * 1000, 2),
        },
    }

    # Check whole-call-pricing-0538 values for audit
    wcp_rows = {r["name"]: r for r in wcp_pareto.get("frontier", []) + wcp_pareto.get("controls", []) + wcp_pareto.get("rows", [])} if isinstance(wcp_pareto, dict) else {}
    out["inputs"]["wcp_pareto_keys"] = list(wcp_pareto.keys()) if isinstance(wcp_pareto, dict) else type(wcp_pareto).__name__
    out["inputs"]["wcp_cal_keys"] = list(wcp_cal.keys()) if isinstance(wcp_cal, dict) else type(wcp_cal).__name__

    out["contradictions"] = {
        "C1_lb64_ll_geometry": {
            "claim": "whole-call-pricing-0538 charged LB64 with +481k DLmr x1 (+123 MB x4 DRAM read misses) from PR #4105/#4111 counts.",
            "fact": "PR #4111 lab/count.sh ran Callgrind with --LL=262144,8,64 (256 KiB per-core L2), NOT 2 MiB L3 share.",
            "impact": "L2 misses that hit in the 2 MiB L3 cost ~8-12 cyc and zero DRAM bandwidth, not ~25-88 cyc RFO + writeback.",
            "resolution": "Directly measured in this probe's Cachegrind 256 KiB vs 2 MiB vs 16 MiB matrix.",
        },
        "C2_insitu_8_vs_10_route": {
            "claim": "fresh-output-pay-once PREDICTIONS.md R4 predicts 10w reads - 8w reads = +0.25 GB [+0.15, +0.38]; archived 0.5.35 first-touch shows insitu-10 - insitu-8 = -0.388 GB.",
            "fact": "src/parallel.rs:3974 whole_output_workers requires threads >= t.phys (10 on i9-10900K). So decode_parallel(8) falls back to StreamDecoder instead of direct placed::contiguous.",
            "impact": "insitu-8 vs insitu-10 compares two different decoder architectures, not 8 vs 10 workers on the L3 cliff. #4104's 8-thread cell must verify which route it executes.",
        },
        "C3_links_hosted_latency_vs_bandwidth": {
            "claim": "pool-1.txt reports links-hosted delta of ~0.9 ms (0.142 -> 0.141 ms/block) using DRAM=25 cyc, L3=8 cyc (17 cyc/line), while twm-LEDGER.md/uc-intermediate report 0.5.35 at 75% of 33.9 GB/s (25.45 GB/s).",
            "fact": f"pool-1.txt saves {lh_r_gb+lh_w_gb:.3f} GB (links-hosted) to {lhe_r_gb+lhe_w_gb:.3f} GB (links-hosted-early) = {(lh_r_gb+lh_w_gb)/25.45*1000:.1f}-{(lhe_r_gb+lhe_w_gb)/25.45*1000:.1f} ms at 25.45 GB/s, yet pool.c's uncontended 17 cyc/line ignores DRAM bus saturation and converts evicted writebacks to L3 hits.",
            "resolution": "Directly tested by measuring Cachegrind 2 MiB vs 16 MiB DLmw/DLmr cliff on real compiled Rust.",
        },
        "C4_plan_finish_conversion_factor": {
            "claim": "PR #4111 uses 60% conversion of Callgrind U_ratio to api_s; front-ranks #3940 shows 0.0978-0.1008 ms/core-ms (~100%).",
            "fact": f"plan+finish U accounts for {pr4111_plan_finish_core_ms_x4:.1f} core-ms = {pr4111_share*100:.1f}% of {api_core_ms_0538:.1f} api core-ms (and CFE cycles = {cfe_core_ms:.1f} core-ms = {cfe_core_ms/api_core_ms_0538*100:.1f}%). Both are consistent once the denominator (plan+finish vs full-call core-ms) is explicit.",
        },
        "C5_host_edges_distinct_regression": {
            "claim": "links-hosted assumes self.edges fits in dst on Wikidata Open blocks.",
            "fact": "uc-intermediate census shows 4*m <= n holds on 231/233 (99.1%) Wikidata x1 blocks, but only 104/119 (87.4%) distinct blocks (overflow up to 62.5 KiB); BOTH 4*m + tape <= n holds on 194/233 (83.3%) x1 vs 2/119 (1.7%) distinct.",
        },
    }

    dest = ROOT / "research/composition-probes/output-hosted-links-cliff/results"
    dest.mkdir(parents=True, exist_ok=True)
    (dest / "audit.json").write_text(json.dumps(out, indent=2) + "\n")
    print(json.dumps(out, indent=2))


if __name__ == "__main__":
    main()
