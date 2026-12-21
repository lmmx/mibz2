#!/usr/bin/env python3
"""Parse the final physical i9 evidence bundle for bench-primitive-catalogue-i9.

Verifies bundle SHA-256 and `completeness == "final"` directly from `origin/evidence`,
attaches full provenance/licence metadata from `dsl/catalogue_spec.py`, and writes
`research/cost-map/results/primitive-catalogue.json`.
"""
from __future__ import annotations

import argparse
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tarfile

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE / "dsl"))
from catalogue_spec import build_catalogue  # noqa: E402

# Map each benchmark arm in catalogue-kernels/src/main.rs to its DSL primitive ID.
ARM_TO_PRIM: dict[str, tuple[str, str, str]] = {
    "crc_ref": ("avx2_pclmul_crc32_barrett", "scalar_ref", "byte"),
    "crc_pclmul": ("avx2_pclmul_crc32_barrett", "pclmulqdq_sse4.1", "byte"),
    "rle1_ref": ("avx2_rle1_quartet_scan", "scalar_ref", "byte"),
    "rle1_avx2": ("avx2_rle1_quartet_scan", "avx2_bmi1", "byte"),
    "wildcopy_ref": ("zstd_wildcopy_16_32", "scalar_slice_copy", "byte"),
    "wildcopy_avx2": ("zstd_wildcopy_16_32", "avx2_wildcopy32", "byte"),
    "repeat_ref": ("libdeflate_pshufb_repeat_copy", "scalar_ref", "byte"),
    "repeat_ssse3": ("libdeflate_pshufb_repeat_copy", "ssse3_pshufb", "byte"),
    "mtf_ref": ("avx2_mtf_front_shift_32", "scalar_copy_within", "sym"),
    "mtf_ssse3": ("avx2_mtf_front_shift_32", "ssse3_3shuffle_near32", "sym"),
    "zr_ref": ("avx2_rle2_zero_run_scan", "scalar_ref", "byte"),
    "zr_avx2": ("avx2_rle2_zero_run_scan", "avx2_bmi1", "byte"),
    "count0_ref": ("avx2_vpsadbw_byte_hist_reduce", "scalar_ref", "byte"),
    "count0_avx2": ("avx2_vpsadbw_byte_hist_reduce", "avx2_popcnt", "byte"),
    "nib_ref": ("simdjson_nibble_vpshufb_classify", "scalar_ref", "byte"),
    "nib_avx2": ("simdjson_nibble_vpshufb_classify", "avx2_vpshufb", "byte"),
    "hist_tiled": ("libcubwt_tiled_histogram_scan", "portable_4way_tiled", "byte"),
    "psum_ref": ("fastpfor_simd_prefix_sum_u32", "scalar_ref", "run"),
    "psum_avx2": ("fastpfor_simd_prefix_sum_u32", "avx2_lane_doubling", "run"),
    "cmp8_ref": ("dp_stream_compact_vpshufb_u8", "scalar_ref", "run"),
    "cmp8_ssse3": ("dp_stream_compact_vpshufb_u8", "ssse3_pshufb_lut", "run"),
    "cmp32_ref": ("dp_stream_compact_vpermd_u32", "scalar_ref", "run"),
    "cmp32_avx2": ("dp_stream_compact_vpermd_u32", "avx2_vpermd_lut", "run"),
    "svb_ref": ("streamvbyte_unpack_vpshufb", "scalar_ref", "run"),
    "svb_ssse3": ("streamvbyte_unpack_vpshufb", "ssse3_pshufb_lut", "run"),
    "segscan_ref": ("dp_segmented_scan_add", "scalar_ref", "run"),
    "p1_gap_ref": ("pass1_accum_gap_profile", "scalar_ref", "run"),
    "p1_thist_ref": ("pass1_thin_symbol_hist", "scalar_ref", "run"),
    "pxor_ref": ("simdjson_prefix_xor_clmul", "scalar_ref", "word64"),
    "pxor_clmul": ("simdjson_prefix_xor_clmul", "pclmulqdq_sse2", "word64"),
    "b2i_ref": ("simdjson_bitmask_to_index_tzcnt", "scalar_ref", "word64"),
    "b2i_bmi1": ("simdjson_bitmask_to_index_tzcnt", "bmi1_tzcnt_blsr", "word64"),
    "sel64_ref": ("succinct_select64_pdep_tzcnt", "scalar_ref", "word64"),
    "sel64_bmi2": ("succinct_select64_pdep_tzcnt", "bmi2_pdep_tzcnt", "word64"),
    "pdep_ref": ("avx2_pdep_pext_scatter_extract", "scalar_ref", "word64"),
    "pdep_bmi2": ("avx2_pdep_pext_scatter_extract", "bmi2_pdep", "word64"),
    "pext_ref": ("avx2_pdep_pext_scatter_extract", "scalar_ref", "word64"),
    "pext_bmi2": ("avx2_pdep_pext_scatter_extract", "bmi2_pext", "word64"),
    "pbig_ref": ("libsais_prefix_bigrams_simd", "scalar_ref", "elem"),
    "pbig_sse2": ("libsais_prefix_bigrams_simd", "sse2_prefix16", "elem"),
    "trans256": ("libsais_transpose_bucket2", "portable_tiled_16x16", "elem"),
    "run_lanes_ref": ("libsais_run_lanes_scatter", "scalar_ref", "byte"),
    "run_lanes_sse2": ("libsais_run_lanes_scatter", "sse2_run16", "byte"),
    "chase_k4": ("avx2_gather_step_k4", "scalar_k4", "row"),
    "chase_k8_gather": ("avx2_gather_step_k8_vpgather", "avx2_vpgatherdd_k8", "row"),
    "rank512": ("succinct_rank512_popcnt", "portable_popcnt_512", "query"),
    "wavelet_step": ("succinct_wavelet_matrix_step", "portable_popcnt_512", "query"),
}


def git_show_bytes(ref_path: str) -> bytes:
    return subprocess.check_output(["git", "show", ref_path], cwd=REPO_ROOT)


def find_latest_final_evidence(recipe: str) -> tuple[str, dict]:
    listing = subprocess.check_output(
        ["git", "ls-tree", "-r", "--name-only", "origin/evidence", f"receipts/{recipe}/"],
        cwd=REPO_ROOT,
        text=True,
    ).splitlines()
    ev_paths = sorted(p for p in listing if p.endswith("/evidence.json"))
    if not ev_paths:
        raise FileNotFoundError(f"No final evidence.json found on origin/evidence for {recipe}")
    latest = ev_paths[-1]
    ev = json.loads(git_show_bytes(f"origin/evidence:{latest}"))
    if ev.get("completeness") != "final":
        raise ValueError(f"{latest} is not final: {ev.get('completeness')!r}")
    return latest, ev


def extract_batch_samples(bundle_path: str, expected_sha256: str) -> list[dict]:
    raw = git_show_bytes(f"origin/evidence:{bundle_path}")
    got_sha = hashlib.sha256(raw).hexdigest()
    if got_sha != expected_sha256:
        raise ValueError(f"SHA-256 mismatch for {bundle_path}: got {got_sha}, want {expected_sha256}")
    samples: list[dict] = []
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        for member in tf.getmembers():
            if member.name.endswith("batch-0000.json") or "/batch-" in member.name and member.name.endswith(".json"):
                f = tf.extractfile(member)
                if f is None:
                    continue
                rec = json.loads(f.read())
                samples.extend(rec.get("samples", []))
    if not samples:
        raise ValueError(f"No samples found inside bundle {bundle_path}")
    return samples


def build_catalogue_json(recipe: str, out_path: Path) -> dict:
    ev_path, ev = find_latest_final_evidence(recipe)
    bundle_rel = ev["bundle"]
    bundle_sha = ev["sha256"]
    samples = extract_batch_samples(bundle_rel, bundle_sha)

    spec_by_id = {p.id: p for p in build_catalogue()}
    by_arm: dict[str, dict] = {}
    for s in samples:
        arm = s["variant"]
        b = s["build"]
        entry = by_arm.setdefault(arm, {})
        entry[b] = {
            "ms_233": s["median_ms"],
            "min_ms_233": s["min_ms"],
            "max_ms_233": s["max_ms"],
            "ns_per_unit": s["ns_per_step"],
            "paired_vs_baseline": s["paired_vs_baseline"],
            "baseline": s["baseline"],
            "exact_blocks": s["exact_blocks"],
            "track": s["track"],
        }

    records = []
    for arm, bdata in sorted(by_arm.items()):
        prim_id, isa_label, unit = ARM_TO_PRIM.get(arm, (arm, "unknown", "unit"))
        spec = spec_by_id.get(prim_id)
        d = bdata.get("default", {})
        j = bdata.get("jcc32", {})
        records.append(
            {
                "arm": arm,
                "primitive_id": prim_id,
                "isa": isa_label,
                "unit": unit,
                "stages": list(spec.stages) if spec else [],
                "provenance": (
                    {
                        "project": spec.provenance.project,
                        "source": spec.provenance.source,
                        "licence": spec.provenance.licence,
                        "commit_or_year": spec.provenance.commit_or_year,
                    }
                    if spec
                    else None
                ),
                "dead_end_note": spec.dead_end_note if spec else "",
                "ms_233_default": d.get("ms_233"),
                "ns_per_unit_default": d.get("ns_per_unit"),
                "ms_233_jcc32": j.get("ms_233"),
                "ns_per_unit_jcc32": j.get("ns_per_unit"),
                "paired_default": d.get("paired_vs_baseline"),
                "paired_jcc32": j.get("paired_vs_baseline"),
                "baseline_arm": d.get("baseline") or j.get("baseline"),
                "track": d.get("track") or j.get("track"),
                "evidence_sha256": bundle_sha,
            }
        )

    out = {
        "schema_version": 1,
        "recipe": recipe,
        "evidence_receipt": ev_path,
        "evidence_bundle": bundle_rel,
        "evidence_sha256": bundle_sha,
        "host": "Intel Core i9-10900K (physical)",
        "corpus": "corpora/wikidata.bz2 (233 Open blocks)",
        "entries": records,
    }
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(out, indent=2, sort_keys=True) + "\n")
    return out


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--recipe", default="bench-primitive-catalogue-i9")
    ap.add_argument(
        "--out",
        type=Path,
        default=REPO_ROOT / "research" / "cost-map" / "results" / "primitive-catalogue.json",
    )
    args = ap.parse_args()
    out = build_catalogue_json(args.recipe, args.out)
    print(f"Wrote {len(out['entries'])} priced arms to {args.out} (bundle sha256={out['evidence_sha256']})")


if __name__ == "__main__":
    main()
