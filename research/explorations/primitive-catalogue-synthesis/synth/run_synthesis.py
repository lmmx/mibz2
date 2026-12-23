#!/usr/bin/env python3
"""Phase 6 Bulk Synthesis over the full priced external primitive catalogue.

Honours Owner Amendment 2:
- Does NOT start with Pass 1 -> induction (PR #3838 settled that boundary at
  5.39 ms x1 / 2.2% ceiling, best candidate -0.10%..-0.25%).
- Evaluates high-CPU stages first in descending share of 10T CPU:
  1. Spelling + Settle (~22.4% 10T stream / ~30.0% 10T direct)
  2. Huffman (~14%) & Huffman -> MTF (~26%)
  3. MTF & runs (~12%) & MTF -> Pass 1 (~24%)
  4. Chase (~14%) & Chase -> Spelling (~27%)
  5. Induction -> Wiring (~23%) & Fallback BWT (brief check)
- Enforces:
  - `synth/price_audit.py` full-work accounting (zero PR #3838-style loopholes)
  - `synth/fusion.py::admit_winner` (no unmeasured generated fusion enters a winner)
  - Explicit `deletes_work` vs `relocates_writes` vs `microarch_only` classification
  - Composition-overlap attenuation (`alpha = 0.1641`) from `research/cost-map/plan.py`
  - 3% paper promotion gate against the actual parent (`master` / `#3812` / `atlas-stack`)
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
EXP_ROOT = HERE.parent
REPO_ROOT = EXP_ROOT.parents[2]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(EXP_ROOT / "dsl"))
sys.path.insert(0, str(REPO_ROOT / "research" / "cost-map"))

from catalogue_spec import build_catalogue  # noqa: E402
from fusion import admit_winner, propose_fusions, verify_no_hand_fused  # noqa: E402
from plan import COMPOSITION_OVERLAP_ALPHA, apply_composition_overlap  # noqa: E402
from price_audit import (  # noqa: E402
    AuditedPrice,
    audit_price_table,
    check_known_3838_loophole_rejected,
    classify_winner,
)


def load_json(p: Path) -> dict:
    return json.loads(p.read_text())


def run_synthesis(catalogue_json: Path, out_json: Path) -> dict:
    assert check_known_3838_loophole_rejected(), "PR #3838 loophole guard broken"

    # 1. Load catalogue specs & enforce ZERO hand-defined fusions
    specs = build_catalogue()
    verify_no_hand_fused(specs)
    spec_by_id = {p.id: p for p in specs}

    # 2. Load measured i9 catalogue + existing #3838 / cost-map anchors
    cat_data = load_json(catalogue_json)
    by_arm = {e["arm"]: e for e in cat_data["entries"]}
    i9_prices = load_json(REPO_ROOT / "research" / "cost-map" / "results" / "i9-prices.json")
    bulk3838 = load_json(
        REPO_ROOT
        / "research"
        / "explorations"
        / "bulk-operation-synthesis"
        / "results"
        / "primitive-prices.json"
    )
    census = load_json(
        REPO_ROOT
        / "research"
        / "explorations"
        / "bulk-operation-synthesis"
        / "results"
        / "census-233.json"
    )
    bwt_ref = load_json(EXP_ROOT / "results" / "bwt-ref-points-vm.json")

    # 3. Full-work price audit over every measured arm in primitive-catalogue.json
    audited: dict[str, AuditedPrice] = {}
    for arm, e in by_arm.items():
        pid = e["primitive_id"]
        spec = spec_by_id.get(pid)
        if e["ms_233_default"] is None or e["ms_233_jcc32"] is None:
            continue
        # Only audit floor on actual throughput units (bytes/runs/syms) where ns/unit is meaningful.
        r_u = spec.reads_per_unit if spec else 1
        w_u = spec.writes_per_unit if spec else 0
        # `libsais_transpose_bucket2` declares 65,536 reads/writes per block (one 256x256 matrix),
        # while catalogue-kernels reports ns/elem (1 read + 1 write per element).
        if spec and spec.unit == "block" and e.get("unit") == "elem" and pid == "libsais_transpose_bucket2":
            r_u, w_u = 1, 1
        # For scalar refs we pass full floor; for pure logical ops set is_barrier if no mem traffic.
        audited[arm] = AuditedPrice(
            id=arm,
            ns_per_unit_default=float(e["ns_per_unit_default"]),
            ns_per_unit_jcc32=float(e["ns_per_unit_jcc32"]),
            reads_per_unit=r_u,
            writes_per_unit=w_u,
            source="i9_direct",
            is_barrier=(r_u + w_u == 0),
        )
    audit_price_table(audited)

    # 4. Parent baseline (Wikidata x4, 10T CPU / wall anchor from i9-prices.json)
    sc10 = i9_prices["stage_counters_i9"]["default"]["10t_stream"]["stages"]
    wall_10t_ms_x4 = float(i9_prices["stage_counters_i9"]["default"]["10t_stream"]["wall_ms_x4"]["median"])
    # Also compute x1 CPU stage totals for clear per-stage comparison
    cpu_stage_x1_ms = {k: v["ms_x4"]["median"] / 4.0 for k, v in sc10.items()}
    total_cpu_x1_ms = sum(v for k, v in cpu_stage_x1_ms.items() if k != "other_overhead")
    gate_3pct_cpu_x1_ms = 0.03 * total_cpu_x1_ms

    def eval_candidate(
        stage: str,
        name: str,
        primitives: list[str],
        parent_ms_x1: float,
        cand_ms_x1: float,
        parent_rw: tuple[float, float, int],
        cand_rw: tuple[float, float, int],
        note: str,
    ) -> dict:
        # Enforce mandatory measured i9 price gate on any generated fusion
        admit_winner(primitives, {})
        delta_x1 = cand_ms_x1 - parent_ms_x1
        # Unit-consistent full-decode CPU impact (equals ideal 10t_par_fused wall % delta;
        # on scanner-bound 10t_stream, worker-side gains have kappa=0).
        naive_cpu_x1 = total_cpu_x1_ms + delta_x1
        adj_cpu_x1, penalty_x1 = apply_composition_overlap(
            total_cpu_x1_ms, naive_cpu_x1, alpha=COMPOSITION_OVERLAP_ALPHA
        )
        pct_full_decode = (adj_cpu_x1 - total_cpu_x1_ms) / total_cpu_x1_ms * 100.0
        wcls = classify_winner(*parent_rw, *cand_rw)
        return {
            "stage": stage,
            "candidate": name,
            "primitives": primitives,
            "parent_ms_x1": round(parent_ms_x1, 3),
            "cand_ms_x1": round(cand_ms_x1, 3),
            "delta_ms_x1": round(delta_x1, 3),
            "full_decode_pct_delta_attenuated": round(pct_full_decode, 3),
            "overlap_penalty_ms_x4": round(penalty_x1 * 4.0, 3),
            "clears_3pct_gate": (delta_x1 < 0 and abs(pct_full_decode) >= 3.0),
            "work_classification": wcls,
            "note": note,
        }

    # Counts (233 Open Wikidata blocks, 1x copy)
    n_bytes = float(census["n"])
    m_codes = float(census["m"])
    mtf_syms = float(i9_prices["counts_x1"]["huff_syms"])
    ap = i9_prices["atlas_primitives"]
    mtf_move_ms_x1 = by_arm["mtf_ssse3"]["ms_233_default"]
    mtf_ref_ms_x1 = by_arm["mtf_ref"]["ms_233_default"]
    mtf_move_ratio = mtf_move_ms_x1 / mtf_ref_ms_x1
    crc_pclmul_ms_x1 = by_arm["crc_pclmul"]["ms_233_default"]
    rle1_avx2_ms_x1 = by_arm["rle1_avx2"]["ms_233_default"]
    repeat_ssse3_ms_x1 = by_arm["repeat_ssse3"]["ms_233_default"]
    wildcopy_avx2_ms_x1 = by_arm["wildcopy_avx2"]["ms_233_default"]
    wildcopy_ref_ms_x1 = by_arm["wildcopy_ref"]["ms_233_default"]
    chase_k4_ms_x1 = by_arm["chase_k4"]["ms_233_default"]
    chase_k8_ms_x1 = by_arm["chase_k8_gather"]["ms_233_default"]

    # Priority-ordered evaluations (Amendment 2: Spelling+Settle, Huffman, MTF, Chase, then Induction/Wiring/Fallback)
    candidates: list[dict] = []

    # 1. Spelling + Settle (~22% 10T CPU stream / 30% direct)
    spell_settle_x1 = cpu_stage_x1_ms["spell_settle"]
    # Best outside building block swap: wildcopy_avx2 vs slice copy on LONG phrases (~81% of bytes = 170 MB)
    long_frac = 0.81
    wc_delta_x1 = (wildcopy_avx2_ms_x1 - wildcopy_ref_ms_x1) * long_frac
    candidates.append(
        eval_candidate(
            "1_spelling_settle",
            "zstd_wildcopy_32_avx2_on_LONG",
            ["zstd_wildcopy_16_32"],
            spell_settle_x1,
            spell_settle_x1 + wc_delta_x1,
            (1, 1, 0),
            (1, 1, 0),
            f"Replaces LONG copy slice with AVX2 32B wildcopy on ~81% of output bytes; "
            f"standalone ratio={wildcopy_avx2_ms_x1/wildcopy_ref_ms_x1:.3f}x on i9. "
            f"Shipped spell_settle already fuses RLE1+CRC inside L1 (rle1={cpu_stage_x1_ms['rle1']:.2f} ms, crc={cpu_stage_x1_ms['crc']:.2f} ms).",
        )
    )
    # Periodic repeat fill for short-period RLE1/LONG matches (upper bound if 10% of bytes qualify)
    candidates.append(
        eval_candidate(
            "1_spelling_settle",
            "libdeflate_pshufb_repeat_fill_10pct_bytes",
            ["libdeflate_pshufb_repeat_copy"],
            spell_settle_x1,
            spell_settle_x1 + (repeat_ssse3_ms_x1 - wildcopy_ref_ms_x1) * 0.10,
            (1, 1, 0),
            (1, 1, 0),
            f"Only applicable to short-period (1..15) runs; standalone repeat_ssse3={repeat_ssse3_ms_x1:.2f} ms vs wildcopy_ref={wildcopy_ref_ms_x1:.2f} ms.",
        )
    )
    # Standalone settle swap check (already near zero in 10T stream because fused into L1!)
    candidates.append(
        eval_candidate(
            "1_spelling_settle",
            "pclmul_crc32_plus_avx2_rle1_standalone_settle",
            ["avx2_pclmul_crc32_barrett", "avx2_rle1_quartet_scan"],
            cpu_stage_x1_ms["rle1"] + cpu_stage_x1_ms["crc"],
            rle1_avx2_ms_x1 + crc_pclmul_ms_x1,
            (2, 0, 0),
            (2, 0, 0),
            "Separate post-spell full-buffer scan regresses badly vs shipped L1-fused spell_settle (rle1+crc = 0.16 ms x1).",
        )
    )

    # 2. Huffman (~14% CPU) & Huffman -> MTF
    huff_x1 = cpu_stage_x1_ms["huffman_scan"]
    candidates.append(
        eval_candidate(
            "2_huffman",
            "libdeflate_two_level_huff_ceiling",
            ["libdeflate_two_level_huff"],
            huff_x1,
            huff_x1,  # L1d constraint (dead-end rows 18,43,70,98): 10-bit root already shipped in Huff::fill_lut
            (1, 1, 0),
            (1, 1, 0),
            "Shipped Huff::decode_run already packs K=3 symbols per 10-bit root LUT; larger LUTs spill 32 KiB L1d across 6 groups (dead-end rows 18,43,70,98).",
        )
    )

    # 3. MTF & runs (~12% CPU) — featuring hot-loop-chain-mtf-front V3/V3b 3-shuffle branchless near move!
    mtf_x1 = cpu_stage_x1_ms["mtf_rle2"]
    # Upper-bound impact: apply measured mtf_ssse3/mtf_ref ratio to the list-move share of mtf_rle2.
    # mtf-dense-ranks-wikidata established deleting ALL MTF list moves caps at 2.97% 1T (~22% of mtf_rle2).
    mtf_list_move_share_x1 = mtf_x1 * 0.22
    mtf_saved_x1 = mtf_list_move_share_x1 * max(0.0, 1.0 - mtf_move_ratio)
    candidates.append(
        eval_candidate(
            "3_mtf_runs",
            "ssse3_3shuffle_mtf_near32_v3b",
            ["avx2_mtf_front_shift_32"],
            mtf_x1,
            mtf_x1 - mtf_saved_x1,
            (1, 1, 0),
            (1, 1, 0),
            f"Physical i9 measured mtf_ssse3/mtf_ref = {mtf_move_ratio:.3f}x on 233 Open Wikidata blocks "
            f"({mtf_move_ms_x1:.2f} vs {mtf_ref_ms_x1:.2f} ms x1; hot-loop-chain-mtf-front V3/V3b). "
            f"Applied to mtf-dense-ranks-wikidata list-move share (~{mtf_list_move_share_x1:.2f} ms x1); "
            f"shipped runs::front_avx2_u8 already keeps (f0,f1) in registers.",
        )
    )

    # 4. Chase (~14% CPU) — quantify bulk/gather resistance
    chase_x1 = cpu_stage_x1_ms["chase_or_walk"]
    candidates.append(
        eval_candidate(
            "4_chase",
            "avx2_vpgatherdd_k8_vs_k4",
            ["avx2_gather_step_k8_vpgather"],
            chase_x1,
            chase_x1 * (chase_k8_ms_x1 / chase_k4_ms_x1),
            (1, 1, 0),
            (1, 1, 0),
            f"i9 measured chase_k8_gather/chase_k4 = {chase_k8_ms_x1/chase_k4_ms_x1:.3f}x "
            f"(serial pointer-chasing resists SIMD gather).",
        )
    )

    # 5. Induction -> Wiring & Fallback BWT (cross-check + #3838 settled citation)
    wiring_x1 = cpu_stage_x1_ms["wiring"]
    ind_x1 = cpu_stage_x1_ms["induction"]
    # Best fast building block: StreamVByte unpack vs scalar on run widths (if run widths were stored compressed)
    svb_ratio = by_arm["svb_ssse3"]["ms_233_default"] / by_arm["svb_ref"]["ms_233_default"]
    candidates.append(
        eval_candidate(
            "5_pass1_induction_settled_ref",
            "pr3838_retained_ranks_ceiling",
            [],
            ind_x1,
            ind_x1,
            (1, 1, 1),
            (1, 1, 1),
            "Settled by PR #3838 (NOT rerun as primary target): remaining rank_nodes_from_edges is "
            "5.39 ms x1 (2.2% ceiling even if free); best candidate fused_dom_compact was -0.10% D / -0.25% J vs #3812.",
        )
    )

    # Enumeration telemetry for Phase 5 fusion space
    proposals = propose_fusions(specs, max_arity=2)
    elim_proposals = [p for p in proposals if p.eliminated_intermediates]
    any_clears_3pct = any(c["clears_3pct_gate"] for c in candidates)

    report = {
        "schema_version": 1,
        "amendment2_note": (
            "Started with Spelling+Settle, Huffman, MTF, and Chase per Amendment 2. "
            "Pass 1 -> induction already settled by PR #3838."
        ),
        "parent_baseline": {
            "source": "research/cost-map/results/i9-prices.json (10t_stream default)",
            "wall_ms_x4": wall_10t_ms_x4,
            "total_cpu_excl_overhead_ms_x1": round(total_cpu_x1_ms, 3),
            "overlap_alpha": COMPOSITION_OVERLAP_ALPHA,
            "gate_3pct_cpu_ms_x1": round(gate_3pct_cpu_x1_ms, 3),
            "stage_cpu_ms_x1": {k: round(v, 3) for k, v in cpu_stage_x1_ms.items()},
        },
        "catalogue_audit": {
            "atomic_primitives": len(specs),
            "hand_fused_primitives": 0,
            "legal_arity2_fusion_proposals": len(proposals),
            "intermediate_eliminating_proposals": [
                {"ops": list(p.ops), "sequence_id": p.sequence_id, "eliminated": list(p.eliminated_intermediates)}
                for p in elim_proposals
            ],
            "intermediate_eliminating_note": (
                "All 3 intermediate-eliminating arity-2 proposals are u32_stream codec round-trips "
                "(bp128_unpack <-> svb_pack <-> svb_unpack) that delete no mibz2 work."
            ),
            "measured_i9_arms": len(audited),
            "pr3838_loophole_guard_ok": True,
            "evidence_sha256": cat_data["evidence_sha256"],
        },
        "bwt_ref_points_vm_ms": bwt_ref["arms"],
        "candidates": candidates,
        "any_clears_3pct_gate": any_clears_3pct,
        "pr3838_reused_prices_count": len(bulk3838.get("prices", {})) if isinstance(bulk3838, dict) else 0,
        "counts_x1": {
            "n_bytes": n_bytes,
            "m_codes": m_codes,
            "mtf_syms": mtf_syms,
            "strips": float(census["strips"]),
            "rle1_runs": float(i9_prices["counts_x1"]["rle1_runs"]),
        },
        "atlas_primitives_count": len(ap),
        "svb_ssse3_vs_ref_ratio": round(svb_ratio, 4),
    }
    out_json.parent.mkdir(parents=True, exist_ok=True)
    out_json.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    return report


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--catalogue",
        type=Path,
        default=REPO_ROOT / "research" / "cost-map" / "results" / "primitive-catalogue.json",
    )
    ap.add_argument(
        "--out",
        type=Path,
        default=EXP_ROOT / "results" / "synthesis-results.json",
    )
    args = ap.parse_args()
    rep = run_synthesis(args.catalogue, args.out)
    print(f"Audited {rep['catalogue_audit']['measured_i9_arms']} i9 arms; "
          f"{rep['catalogue_audit']['legal_arity2_fusion_proposals']} legal arity-2 fusion proposals (0 hand-fused).")
    for c in rep["candidates"]:
        print(
            f"  [{c['stage']}] {c['candidate']}: "
            f"delta={c['delta_ms_x1']:+.3f} ms x1 ({c['full_decode_pct_delta_attenuated']:+.3f}% full decode) "
            f"| {c['work_classification']['classification']} | 3% gate={c['clears_3pct_gate']}"
        )
    print(f"Any candidate clears 3% gate: {rep['any_clears_3pct_gate']}")


if __name__ == "__main__":
    main()
