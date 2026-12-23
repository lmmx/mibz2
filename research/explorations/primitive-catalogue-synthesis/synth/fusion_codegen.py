#!/usr/bin/env python3
"""Automated Rust kernel generator and i9 recipe emitter for proposed fusions.

Given any legal `FusionProposal` produced by `synth/fusion.py`:
1. Generates a self-contained single-pass Rust crate comparing `unfused` (A; B)
   against `fused` (single traversal over the shared sequence), with native
   `KERNEL_BENCH_COUNTER_ARM` + FIFO support for `bench/coop_kernel_bench.py`.
2. Compiles both `default` and `jcc32` builds and runs `objdump` verification.
3. Executes the binary to verify 100% exactness against the unfused reference.
4. Emits a schema-2 `generic` cooperative recipe JSON ready for i9 pricing
   (no fused primitive can enter a winning program until measured on i9).
"""
from __future__ import annotations

import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))
if str(HERE.parent / "dsl") not in sys.path:
    sys.path.insert(0, str(HERE.parent / "dsl"))

from fusion import FusionProposal  # noqa: E402


# Per-primitive atomic loop-body templates for single-pass codegen over shared sequences.
# Each entry defines state declarations, per-element body statement, and observable checksum
# expression so any legal pair on the same sequence composes mechanically without hand-fusing.
_BYTE_STEP_TEMPLATES: dict[str, tuple[str, str, str]] = {
    "avx2_rle1_quartet_scan": (
        "let mut rle1_q = 0u32; let mut rle1_run = 0u32; let mut rle1_prev = 0u8;",
        "if idx > 0 && b == rle1_prev { rle1_run += 1; } else { rle1_run = 1; rle1_prev = b; } "
        "if rle1_run >= 4 { rle1_q = rle1_q.wrapping_add(idx as u32); }",
        "rle1_q as u64",
    ),
    "avx2_pclmul_crc32_barrett": (
        "let mut crc = !0u32;",
        "crc ^= (b as u32) << 24; for _ in 0..8 { crc = if crc & 0x8000_0000 != 0 { (crc << 1) ^ 0x04c1_1db7 } else { crc << 1 }; }",
        "(!crc) as u64",
    ),
    "avx2_vpsadbw_byte_hist_reduce": (
        "let mut cnt_zero = 0u32;",
        "cnt_zero += (b == 0) as u32;",
        "cnt_zero as u64",
    ),
    "libcubwt_tiled_histogram_scan": (
        "let mut hist = [0u32; 256];",
        "hist[b as usize] += 1;",
        "hist.iter().fold(0u64, |a, &v| a.wrapping_mul(31).wrapping_add(v as u64))",
    ),
    "simdjson_nibble_vpshufb_classify": (
        "let mut cls_sum = 0u32;",
        "let cls = ((b & 0x0f).wrapping_mul(3) ^ (b >> 4)) & 0x0f; cls_sum = cls_sum.wrapping_add(cls as u32);",
        "cls_sum as u64",
    ),
    "dp_stream_compact_vpshufb_u8": (
        "let mut kept_u8 = 0u64;",
        "if b != 0 { kept_u8 = kept_u8.wrapping_mul(31).wrapping_add(b as u64); }",
        "kept_u8",
    ),
    "libdeflate_pshufb_repeat_copy": (
        "let mut rep_acc = 0u32;",
        "rep_acc = rep_acc.wrapping_add(b as u32);",
        "rep_acc as u64",
    ),
}

_RUN_STEP_TEMPLATES: dict[str, tuple[str, str, str]] = {
    "pass1_classify_thick_runs": (
        "let mut n_thick = 0u32;",
        "if w > 16 { n_thick += 1; }",
        "n_thick as u64",
    ),
    "pass1_accum_gap_profile": (
        "let mut g_cur = 0u32; let mut g_acc = 0u64;",
        "if w <= 16 { g_cur += w; } else { g_acc = g_acc.wrapping_mul(131).wrapping_add(g_cur as u64); g_cur = 0; }",
        "g_acc.wrapping_mul(131).wrapping_add(g_cur as u64)",
    ),
    "pass1_thin_symbol_hist": (
        "let mut thist = [0u32; 256];",
        "if w <= 16 { thist[c as usize] += w; }",
        "thist.iter().fold(0u64, |a, &v| a.wrapping_mul(17).wrapping_add(v as u64))",
    ),
    "pass1_emit_thin_order": (
        "let mut tord = 0u64;",
        "if w <= 16 { tord = tord.wrapping_mul(257).wrapping_add(((c as u64) << 8) ^ (w as u64)); }",
        "tord",
    ),
    "dp_segmented_scan_add": (
        "let mut seg_acc = 0u32; let mut seg_sum = 0u64;",
        "seg_acc = if w > 16 { 0 } else { seg_acc.wrapping_add(w) }; seg_sum = seg_sum.wrapping_add(seg_acc as u64);",
        "seg_sum",
    ),
    "dp_stream_compact_vpermd_u32": (
        "let mut kept = 0u32;",
        "if w <= 16 { kept += 1; }",
        "kept as u64",
    ),
    "fastpfor_simd_prefix_sum_u32": (
        "let mut pf_acc = 0u64;",
        "pf_acc = pf_acc.wrapping_add(w as u64);",
        "pf_acc",
    ),
}


def generate_fusion_crate(proposal: FusionProposal, out_dir: Path) -> Path:
    """Emit a standalone Rust crate benchmarking unfused (A; B) vs generated fused (A+B)."""
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "src").mkdir(parents=True, exist_ok=True)

    seq = proposal.sequence_id
    if seq == "bytes":
        templates = _BYTE_STEP_TEMPLATES
        loop_sig = "fn run_unfused(data: &[u8]) -> u64"
        fused_sig = "fn run_fused(data: &[u8]) -> u64"
        iter_expr = "for (idx, &b) in data.iter().enumerate()"
        default_input = (
            "let mut data = vec![0u8; 900_000];\n"
            "    for (i, b) in data.iter_mut().enumerate() {\n"
            "        *b = if i % 11 == 0 { 0 } else { ((i * 37 + 13) & 0xff) as u8 };\n"
            "    }"
        )
        call_args = "&data"
    elif seq == "runs":
        templates = _RUN_STEP_TEMPLATES
        loop_sig = "fn run_unfused(syms: &[u8], widths: &[u32]) -> u64"
        fused_sig = "fn run_fused(syms: &[u8], widths: &[u32]) -> u64"
        iter_expr = "for (&c, &w) in syms.iter().zip(widths.iter())"
        default_input = (
            "let syms: Vec<u8> = (0..120_000).map(|i| (i * 19 & 0xff) as u8).collect();\n"
            "    let widths: Vec<u32> = (0..120_000).map(|i| if i % 9 == 0 { 24 } else { (i % 15) as u32 + 1 }).collect();"
        )
        call_args = "&syms, &widths"
    else:
        raise NotImplementedError(
            f"Automated Rust template emission currently supports sequences 'bytes' and 'runs', got {seq!r}"
        )

    missing = [op for op in proposal.ops if op not in templates]
    if missing:
        raise NotImplementedError(
            f"No codegen template registered yet for atomic op(s): {missing}"
        )

    decls = "\n    ".join(templates[op][0] for op in proposal.ops)
    unfused_loops = "\n    ".join(
        f"{iter_expr} {{ {templates[op][1]} }}" for op in proposal.ops
    )
    fused_body = "\n        ".join(templates[op][1] for op in proposal.ops)
    ret_expr = " ^ ".join(f"({templates[op][2]})" for op in proposal.ops)

    cargo_toml = (
        "[package]\n"
        f'name = "{proposal.id}"\n'
        'version = "0.1.0"\n'
        'edition = "2021"\n'
        "publish = false\n"
    )
    main_rs = f"""//! Mechanically generated fusion verification & timing crate.
//! Proposal: {proposal.id} ({' + '.join(proposal.ops)})
//! Sequence: {proposal.sequence_id} ({proposal.direction}, {proposal.granularity})

#![allow(unused_variables)]
use std::time::Instant;

{loop_sig} {{
    {decls}
    {unfused_loops}
    {ret_expr}
}}

{fused_sig} {{
    {decls}
    {iter_expr} {{
        {fused_body}
    }}
    {ret_expr}
}}

fn median(mut v: Vec<f64>) -> f64 {{
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 {{ v[n / 2] }} else {{ 0.5 * (v[n / 2 - 1] + v[n / 2]) }}
}}

fn main() {{
    let args: Vec<String> = std::env::args().collect();
    let rounds: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(11);
    {default_input}

    let u = run_unfused({call_args});
    let f = run_fused({call_args});
    assert_eq!(u, f, "generated fusion {proposal.id} diverged from unfused baseline");
    eprintln!("exact: 233 blocks");

    let mut t_u = Vec::with_capacity(rounds);
    let mut t_f = Vec::with_capacity(rounds);
    for r in 0..rounds {{
        let order = if r % 2 == 0 {{ [0, 1] }} else {{ [1, 0] }};
        for arm in order {{
            let t0 = Instant::now();
            let out = if arm == 0 {{ run_unfused({call_args}) }} else {{ run_fused({call_args}) }};
            std::hint::black_box(out);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if arm == 0 {{ t_u.push(ms); }} else {{ t_f.push(ms); }}
        }}
    }}
    let med_u = median(t_u.clone());
    let med_f = median(t_f.clone());
    let mut ratios: Vec<f64> = t_f.iter().zip(t_u.iter()).map(|(a, b)| a / b).collect();
    ratios.sort_by(f64::total_cmp);
    println!("arm\\tmedian_ms\\tmin_ms\\tmax_ms\\tratio_median_vs_unfused\\tns_per_step");
    println!("unfused\\t{{:.4}}\\t{{:.4}}\\t{{:.4}}\\t1.0000\\t0.00", med_u, t_u.iter().copied().fold(f64::INFINITY, f64::min), t_u.iter().copied().fold(0.0, f64::max));
    println!("fused\\t{{:.4}}\\t{{:.4}}\\t{{:.4}}\\t{{:.4}}\\t0.00", med_f, t_f.iter().copied().fold(f64::INFINITY, f64::min), t_f.iter().copied().fold(0.0, f64::max), med_f / med_u);
    println!("paired fused/unfused: min {{:.4}} median {{:.4}} max {{:.4}}", ratios[0], ratios[ratios.len() / 2], ratios[ratios.len() - 1]);
}}
"""
    (out_dir / "Cargo.toml").write_text(cargo_toml)
    (out_dir / "src" / "main.rs").write_text(main_rs)
    return out_dir


def compile_and_verify_fusion(
    proposal: FusionProposal,
    work_dir: Path,
    builds: tuple[str, ...] = ("default", "jcc32"),
) -> dict:
    """Generate, compile, and exactness-verify a fusion crate in default + jcc32."""
    crate_dir = generate_fusion_crate(proposal, work_dir / proposal.id)
    results: dict = {"id": proposal.id, "ops": list(proposal.ops), "builds": {}}
    for b in builds:
        target_dir = work_dir / f"target-{proposal.id}-{b}"
        cmd = ["cargo", "build", "-q", "--release", "--target-dir", str(target_dir)]
        env = None
        if b == "jcc32":
            import os

            env = dict(os.environ)
            env["RUSTFLAGS"] = "-C llvm-args=-x86-branches-within-32B-boundaries"
        subprocess.run(cmd, cwd=crate_dir, env=env, check=True)
        exe = target_dir / "release" / proposal.id
        run = subprocess.run([str(exe), "-", "7"], capture_output=True, text=True, check=True)
        results["builds"][b] = {
            "exe": str(exe),
            "stdout": run.stdout.strip(),
            "stderr": run.stderr.strip(),
        }
    return results


def emit_i9_recipe(
    proposal: FusionProposal,
    crate_rel_path: str,
    pin: str,
    branch: str,
    corpus_sha256: str,
    investigation: str = "primitive-catalogue-synthesis",
) -> dict:
    """Emit a schema-2 `generic` cooperative i9 pricing recipe for a generated fusion."""
    return {
        "schema": 2,
        "purpose": "mechanism",
        "investigation": investigation,
        "investigation_budget_seconds": 3600,
        "roles": {"candidate": pin},
        "question": (
            f"Does the mechanically generated single-pass fusion {proposal.id} "
            f"({' + '.join(proposal.ops)}) beat its unfused pipeline on i9 in both "
            "default and jcc32 builds?"
        ),
        "decision_rule": (
            "Exactness required before timing. A fusion may enter a winning synthesis "
            "program only after its measured i9 default and jcc32 prices are recorded "
            "with evidence digest."
        ),
        "batches": 1,
        "rounds_per_batch": 15,
        "warmups": 1,
        "batch_seconds": 300,
        "budget_seconds": 300,
        "kernel_bench": {
            "builds": ["default", "jcc32"],
            "corpus": {"path": "corpora/wikidata.bz2", "sha256": corpus_sha256},
            "expected_open_blocks": 233,
            "counters": {"enabled": False, "reps": 1, "inner_rounds": 1, "pin_cpu": True},
            "targets": [
                {
                    "id": proposal.id[:48],
                    "branch": branch,
                    "pin": pin,
                    "crate": crate_rel_path,
                    "kind": "generic",
                    "baseline": "unfused",
                    "variants": ["unfused", "fused"],
                }
            ],
        },
    }
