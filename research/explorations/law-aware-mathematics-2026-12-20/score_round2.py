#!/usr/bin/env python3
"""Score Round 2/3 real-data micro-kernel results against pre-registration pin e93245751.

Reads (read-only):
  - research/explorations/law-aware-mathematics-2026-12-20/results/round2-pre-reg-pricing.json
  - research/explorations/law-aware-mathematics-2026-12-20/results/k_*_{default,jcc32}.txt

Writes:
  - research/explorations/law-aware-mathematics-2026-12-20/results/round2-scored-pricing.json
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
RES = HERE / "results"
sys.path.insert(0, str(ROOT / "research" / "cost-map"))
import plan  # type: ignore

ALPHA = plan.COMPOSITION_OVERLAP_ALPHA
OUT_BYTES_X4 = plan.OUT_BYTES_X4
KAPPA = 0.1040

PARENT_3812_D = 98.552
PARENT_3812_J = 98.646

STAGE_CPU_X4 = {
    "huffman_scan": 142.42,
    "mtf_rle2": 122.78,
    "pass1": 122.29,
    "elim_construct": 34.86,
    "elimination": 115.97,
    "elim_seal": 38.22,
    "wiring": 48.09,
    "chase_or_walk": 147.74,
    "spelling": 151.97,
    "settle_l1": 79.69,
}


def project(parent_ms: float, delta_cpu_x4_ms: float, kappa: float = KAPPA) -> dict:
    naive = parent_ms + delta_cpu_x4_ms * kappa
    adj, pen = plan.apply_composition_overlap(parent_ms, naive, ALPHA)
    return {
        "parent_ms": round(parent_ms, 3),
        "delta_cpu_x4_ms": round(delta_cpu_x4_ms, 2),
        "naive_wall_ms": round(naive, 3),
        "overlap_penalty_ms": round(pen, 3),
        "wall_ms": round(adj, 3),
        "delta_pct": round((adj / parent_ms - 1.0) * 100.0, 2),
        "gb_s": round(OUT_BYTES_X4 / (adj * 1e6), 3),
        "pass_4pct": adj <= parent_ms * 0.96,
        "pass_10pct": adj <= parent_ms * 0.90,
    }


def parse_huff(path: Path) -> dict[int, dict]:
    out = {}
    for line in path.read_text().splitlines():
        m = re.match(
            r"Arm\s+(\d+):\s+(.+?):\s+decode=\s*([0-9.]+)\s+ms\s+\(([0-9.]+)x\)\s+build=\s*([0-9.]+)\s+ms\s+total=\s*([0-9.]+)\s+ms\s+\(([0-9.]+)x\)",
            line,
        )
        if m:
            arm = int(m.group(1))
            out[arm] = {
                "label": m.group(2).strip(),
                "decode_ms": float(m.group(3)),
                "decode_ratio": float(m.group(4)),
                "build_ms": float(m.group(5)),
                "total_ms": float(m.group(6)),
                "ratio": float(m.group(7)),
            }
    return out


def parse_med(path: Path) -> dict[int, dict]:
    out = {}
    for line in path.read_text().splitlines():
        m = re.match(
            r"Arm\s+(\d+):\s+(.+?)\s*:\s*med=\s*([0-9.]+)\s+ms\s+\[min=([0-9.]+),\s*max=([0-9.]+)\]\s+\(([0-9.]+)x,\s*([0-9.]+)\s+ns/",
            line,
        )
        if m:
            arm = int(m.group(1))
            out[arm] = {
                "label": m.group(2).strip(),
                "med_ms": float(m.group(3)),
                "ratio": float(m.group(6)),
                "ns_per_unit": float(m.group(7)),
            }
    return out


def main() -> None:
    pre_reg = json.loads((RES / "round2-pre-reg-pricing.json").read_text())

    a1_d, a1_j = parse_huff(RES / "k_a1_huff2_default.txt"), parse_huff(RES / "k_a1_huff2_jcc32.txt")
    a2_d, a2_j = parse_med(RES / "k_a2_mtf2_default.txt"), parse_med(RES / "k_a2_mtf2_jcc32.txt")
    b1_d, b1_j = parse_med(RES / "k_b1_elim2_default.txt"), parse_med(RES / "k_b1_elim2_jcc32.txt")
    b3_d, b3_j = parse_med(RES / "k_b3_pass1_default.txt"), parse_med(RES / "k_b3_pass1_jcc32.txt")
    c1_d, c1_j = parse_med(RES / "k_c1_spell16_default.txt"), parse_med(RES / "k_c1_spell16_jcc32.txt")
    c2_d, c2_j = parse_med(RES / "k_c2_chase_lcp_default.txt"), parse_med(RES / "k_c2_chase_lcp_jcc32.txt")

    # Map every measured arm against its pre-registered candidate (if any)
    entries = [
        ("A1_B9_u32_2blk", "A1_B9_u32_2blk", "huffman_scan", a1_d[1]["ratio"], a1_j[1]["ratio"], "All 431 blocks + 5 guardrails"),
        ("A1_B10_u16_2blk", "A1_B10_u16_2blk", "huffman_scan", a1_d[2]["ratio"], a1_j[2]["ratio"], "All 431 blocks + 5 guardrails"),
        ("A1_B10_u32_48K_ctrl", None, "huffman_scan", a1_d[3]["ratio"], a1_j[3]["ratio"], "All 431 blocks + 5 guardrails"),
        ("A2_ymmmtf_2blk_alg", "A2_ymmmtf_2blk", "mtf_rle2", a2_d[1]["ratio"], a2_j[1]["ratio"], "All non-Open w/ pos256 empty"),
        ("A2_ymmmtf_2blk_tbl", "A2_ymmmtf_2blk", "mtf_rle2", a2_d[2]["ratio"], a2_j[2]["ratio"], "All non-Open w/ pos256 empty"),
        ("B1_elim1_z2_symm_ctrl", None, "elimination", b1_d[1]["ratio"], b1_j[1]["ratio"], "Open only (0 non-Open waste)"),
        ("B1_elim2_branched_ctrl", None, "elimination", b1_d[2]["ratio"], b1_j[2]["ratio"], "Open only (0 non-Open waste)"),
        ("B1_elim2_z2_symm", "B1_elim2_z2_symm", "elimination", b1_d[3]["ratio"], b1_j[3]["ratio"], "Open only (0 non-Open waste)"),
        ("B3_pass1_avx2_scan", "B3_pass1_avx2_scan", "pass1", b3_d[1]["ratio"], b3_j[1]["ratio"], "Open only (0 non-Open waste)"),
        ("C1_spell8_xmm", "C1_spell16_litcomp", "spelling", c1_d[1]["ratio"], c1_j[1]["ratio"], "Open only (0 non-Open waste)"),
        ("C1_spell16_avx2", "C1_spell16_litcomp", "spelling", c1_d[2]["ratio"], c1_j[2]["ratio"], "Open only (0 non-Open waste)"),
        ("C2_cluster96_barrier", "C2_cluster96_chase", "chase_or_walk", c2_d[1]["ratio"], c2_j[1]["ratio"], "Open only (0 non-Open waste)"),
        ("C2_cluster384_barrier", None, "chase_or_walk", c2_d[2]["ratio"], c2_j[2]["ratio"], "Open only (0 non-Open waste)"),
    ]
    if 3 in c2_d and 4 in c2_d:
        r_ref_d = c2_d[4]["med_ms"] / c2_d[3]["med_ms"]
        r_ref_j = c2_j[4]["med_ms"] / c2_j[3]["med_ms"]
        entries.append(("C2_unif_refill_vs_bar", None, "chase_or_walk", c2_d[3]["ratio"], c2_j[3]["ratio"], "Open only (0 non-Open waste)"))
        entries.append(("C2_clus_refill_vs_unif", "C2_cluster96_chase", "chase_or_walk", r_ref_d, r_ref_j, "Open only (0 non-Open waste)"))
        entries.append(("C2_clus_refill_vs_bar", None, "chase_or_walk", c2_d[4]["ratio"], c2_j[4]["ratio"], "Open only (0 non-Open waste)"))

    scored = {}
    print(f"Parent PR #3812: D={PARENT_3812_D:.3f} ms, J={PARENT_3812_J:.3f} ms | "
          f"4% gate: D<={PARENT_3812_D*0.96:.3f} / J<={PARENT_3812_J*0.96:.3f} ms | alpha={ALPHA}")
    print("-" * 124)
    print(f"{'ID':24s} {'Stage':14s} {'PreReg':>7s} {'MeasD':>7s} {'MeasJ':>7s} {'ErrD':>7s} {'WallD':>8s} {'d%D':>7s} {'WallJ':>8s} {'d%J':>7s} {'WinBoth?':>9s}")
    print("-" * 124)

    winners_by_stage: dict[str, tuple[str, float, float, float, float]] = {}
    for cid, pre_key, stage, rd, rj, non_open in entries:
        pre_r = pre_reg[pre_key]["expected_ratio"] if pre_key and pre_key in pre_reg else None
        err_d = round(rd - pre_r, 4) if pre_r is not None else None
        err_j = round(rj - pre_r, 4) if pre_r is not None else None
        dcpu_d = STAGE_CPU_X4[stage] * (rd - 1.0)
        dcpu_j = STAGE_CPU_X4[stage] * (rj - 1.0)
        proj_d = project(PARENT_3812_D, dcpu_d)
        proj_j = project(PARENT_3812_J, dcpu_j)
        win_both = (rd < 1.0) and (rj < 1.0)
        if win_both and "vs_bar" not in cid:
            prev = winners_by_stage.get(stage)
            if prev is None or max(rd, rj) < max(prev[1], prev[2]):
                winners_by_stage[stage] = (cid, rd, rj, dcpu_d, dcpu_j)
        scored[cid] = {
            "pre_reg_key": pre_key,
            "stage": stage,
            "pre_reg_ratio": pre_r,
            "measured_ratio_default": round(rd, 4),
            "measured_ratio_jcc32": round(rj, 4),
            "forecast_error_default": err_d,
            "forecast_error_jcc32": err_j,
            "proj_3812_default": proj_d,
            "proj_3812_jcc32": proj_j,
            "win_both_builds": win_both,
            "non_open": non_open,
        }
        pre_s = f"{pre_r:.3f}x" if pre_r is not None else "  ctrl"
        err_s = f"{err_d:+.3f}" if err_d is not None else "   --"
        print(
            f"{cid:24s} {stage:14s} {pre_s:>7s} {rd:6.3f}x {rj:6.3f}x {err_s:>7s} "
            f"{proj_d['wall_ms']:8.3f} {proj_d['delta_pct']:+6.2f}% "
            f"{proj_j['wall_ms']:8.3f} {proj_j['delta_pct']:+6.2f}% "
            f"{'YES' if win_both else 'no':>9s}"
        )

    print("-" * 124)
    if winners_by_stage:
        comp_d_cpu = sum(v[3] for v in winners_by_stage.values())
        comp_j_cpu = sum(v[4] for v in winners_by_stage.values())
        comp_names = [v[0] for v in winners_by_stage.values()]
    else:
        comp_d_cpu = 0.0
        comp_j_cpu = 0.0
        comp_names = []
    comp_d = project(PARENT_3812_D, comp_d_cpu)
    comp_j = project(PARENT_3812_J, comp_j_cpu)
    scored["COMP_MEASURED_WINNERS"] = {
        "members": comp_names,
        "proj_3812_default": comp_d,
        "proj_3812_jcc32": comp_j,
        "pass_4pct_both": comp_d["pass_4pct"] and comp_j["pass_4pct"],
        "pass_10pct_both": comp_d["pass_10pct"] and comp_j["pass_10pct"],
    }
    print(
        f"{'COMP_MEASURED_WINNERS':24s} {'orthogonal':14s} {'--':>7s} {'--':>7s} {'--':>7s} {'--':>7s} "
        f"{comp_d['wall_ms']:8.3f} {comp_d['delta_pct']:+6.2f}% "
        f"{comp_j['wall_ms']:8.3f} {comp_j['delta_pct']:+6.2f}% "
        f"{'PASS!' if comp_d['pass_4pct'] and comp_j['pass_4pct'] else 'miss':>9s}"
    )
    print(f"Winners in BOTH builds: {comp_names}")
    print(f"Pre-reg pin e93245751 COMP_PRE_REG_ALL: {pre_reg['COMP_PRE_REG_ALL']['forecast_3812_D']['wall_ms']:.3f} ms D "
          f"({pre_reg['COMP_PRE_REG_ALL']['forecast_3812_D']['delta_pct']:+.2f}%)")

    out_path = RES / "round2-scored-pricing.json"
    out_path.write_text(json.dumps(scored, indent=2) + "\n")
    print(f"Wrote {out_path}")


if __name__ == "__main__":
    main()
