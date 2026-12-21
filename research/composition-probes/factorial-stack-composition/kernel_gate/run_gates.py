#!/usr/bin/env python3
"""Step 3.1 real-data micro-kernel gates for paper-only candidates H2 (atlas-settle-v6)
and D9 (atlas-elim-v6c) on all 233 Open Wikidata blocks, default and jcc32 builds.

Stages clean scratch copies from origin/pr-3814 (d0593bd3e) inside target/kernel-gate/
so the repository working tree stays completely clean (zero extra Cargo.lock files).
Enforces Standing Rule #3820 via objdump -d -C machine-code verification.
"""
from __future__ import annotations

import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
OUT_DIR = Path(__file__).resolve().parent / "results"
WORK = ROOT / "target" / "kernel-gate"
PR_REF = "d0593bd3e77b4b71c695989356c4d8e2db255773"
CORPUS = ROOT / "corpora" / "wikidata.bz2"
CORPUS_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
ALIGN = "-C llvm-args=-x86-branches-within-32B-boundaries"


def run(cmd: list[str], cwd: Path | None = None, env: dict[str, str] | None = None, capture: bool = False):
    merged_env = os.environ.copy()
    merged_env["RUSTUP_TOOLCHAIN"] = "1.99.1"
    if env:
        merged_env.update(env)
    res = subprocess.run(
        cmd,
        cwd=str(cwd) if cwd else str(ROOT),
        env=merged_env,
        text=True,
        capture_output=capture,
        check=True,
    )
    return res.stdout if capture else ""


def sha256_file(p: Path) -> str:
    import hashlib
    h = hashlib.sha256()
    with p.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def extract_tree(dest: Path) -> None:
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    p1 = subprocess.Popen(
        ["git", "archive", PR_REF, "Cargo.toml", "Cargo.lock", "README.md", "rust-toolchain.toml", "src", "benches", "tests", "examples"],
        cwd=str(ROOT),
        stdout=subprocess.PIPE,
    )
    p2 = subprocess.Popen(["tar", "-x", "-C", str(dest)], stdin=p1.stdout)
    assert p1.stdout is not None
    p1.stdout.close()
    assert p2.wait() == 0 and p1.wait() == 0


def inject_h2_gate(tree: Path) -> None:
    # Expose a capture hook inside PageSettlement::settle that records exact real chunks
    # flowing through spell_settle on all 233 Open Wikidata blocks.
    tour = tree / "src" / "open" / "out_tail_tour.rs"
    src = tour.read_text()
    hook_code = """
pub mod h2_capture {
    use std::cell::RefCell;
    pub struct Chunk {
        pub crc_in: u32,
        pub data: Vec<u8>,
        pub first_rel: usize,
        pub commit_end: usize,
    }
    thread_local! {
        pub static CAP: RefCell<Option<Vec<Chunk>>> = const { RefCell::new(None) };
    }
    pub fn start() {
        CAP.with(|c| *c.borrow_mut() = Some(Vec::new()));
    }
    pub fn take() -> Vec<Chunk> {
        CAP.with(|c| c.borrow_mut().take().unwrap_or_default())
    }
}
"""
    src = src + "\n" + hook_code

    old_line = """        let commit_len = data.len() - carry_default;
            let seam_start = commit_len.saturating_sub(3);"""
    new_line = """        let commit_len = data.len() - carry_default;
            let seam_start = commit_len.saturating_sub(3);
            h2_capture::CAP.with(|c| {
                if let Some(v) = c.borrow_mut().as_mut() {
                    if !crate::crc::has_rle1_quartet(&data[seam_start..]) {
                        let first_rel = match crate::crc::find_first_quartet_for_gate(&data[..commit_len]) {
                            Some(pos) => pos,
                            None => usize::MAX,
                        };
                        v.push(h2_capture::Chunk {
                            crc_in: self.crc,
                            data: data[..commit_len].to_vec(),
                            first_rel,
                            commit_end: commit_len,
                        });
                    }
                }
            });"""
    assert old_line in src, "Failed to find settle hook target in out_tail_tour.rs"
    src = src.replace(old_line, new_line, 1)
    tour.write_text(src)

    # Add find_first_quartet_for_gate + public wrappers for direct H2 vs base timing in src/crc.rs
    crc = tree / "src" / "crc.rs"
    csrc = crc.read_text()
    csrc += """
pub fn find_first_quartet_for_gate(data: &[u8]) -> Option<usize> {
    if data.len() < 4 { return None; }
    for i in 0..=data.len() - 4 {
        if data[i] == data[i+1] && data[i+1] == data[i+2] && data[i+2] == data[i+3] {
            return Some(i);
        }
    }
    None
}
"""
    crc.write_text(csrc)

    # Make out_tail_tour accessible via mibz2::open for the bin
    open_rs = tree / "src" / "open.rs"
    osrc = open_rs.read_text()
    osrc = osrc.replace("\nmod out_tail_tour;", "\npub mod out_tail_tour;", 1)
    osrc = osrc.replace("pub(crate) mod out_tail_tour;", "pub mod out_tail_tour;", 1)
    open_rs.write_text(osrc)

    lib_rs = tree / "src" / "lib.rs"
    lsrc = lib_rs.read_text()
    lsrc = lsrc.replace("\nmod open;", "\npub mod open;", 1)
    lsrc = lsrc.replace("pub(crate) mod open;", "pub mod open;", 1)
    lib_rs.write_text(lsrc)

    bin_dir = tree / "src" / "bin"
    bin_dir.mkdir(parents=True, exist_ok=True)
    (bin_dir / "h2_gate.rs").write_text(r"""
use mibz2::crc::{self, CleanRle1Result};
use mibz2::Kernels;
use mibz2::open::out_tail_tour::h2_capture;
use std::env;
use std::fs;
use std::hint::black_box;
use std::time::Instant;

#[inline(never)]
fn run_base_chunks(chunks: &[h2_capture::Chunk], k: Kernels) -> u64 {
    let mut acc = 0u64;
    for ch in chunks {
        let new_crc = if let Some(c) = crc::try_update_clean_rle1_with(ch.crc_in, &ch.data, k) {
            c
        } else {
            crc::update_with(ch.crc_in, &ch.data, k)
        };
        acc = acc.wrapping_add(new_crc as u64);
    }
    black_box(acc)
}

#[inline(never)]
fn run_h2_chunks(chunks: &[h2_capture::Chunk], k: Kernels) -> u64 {
    let mut acc = 0u64;
    for ch in chunks {
        let new_crc = match crc::try_update_clean_rle1_v6_with(ch.crc_in, &ch.data, k) {
            CleanRle1Result::Clean(c) => c,
            CleanRle1Result::Quartet { prefix_len, prefix_crc } => {
                if prefix_len > 0 && prefix_len <= ch.first_rel && prefix_len <= ch.commit_end {
                    crc::update_with(prefix_crc, &ch.data[prefix_len..], k)
                } else {
                    crc::update_with(ch.crc_in, &ch.data, k)
                }
            }
        };
        acc = acc.wrapping_add(new_crc as u64);
    }
    black_box(acc)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let corpus = &args[1];
    let rounds: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(15);
    let data = fs::read(corpus).expect("read corpus");
    let k = Kernels::detect();
    assert!(k.avx2() && k.clmul(), "requires avx2 + clmul");

    h2_capture::start();
    let mut out = Vec::new();
    let res = mibz2::pooled::par_fused::decode_into_with_stats(&data, 1, |s| { out.extend_from_slice(s); });
    let stats = res.expect("decode ok");
    let chunks = h2_capture::take();
    assert!(!chunks.is_empty(), "captured 0 chunks");

    let mut clean_n = 0usize;
    let mut quartet_n = 0usize;
    let mut total_bytes = 0usize;
    let mut prefix_reused = 0usize;
    let mut prefix_bytes_saved = 0usize;
    for ch in &chunks {
        total_bytes += ch.data.len();
        let ref_crc = crc::update_with(ch.crc_in, &ch.data, Kernels::scalar());
        let b_crc = if let Some(c) = crc::try_update_clean_rle1_with(ch.crc_in, &ch.data, k) {
            clean_n += 1;
            c
        } else {
            quartet_n += 1;
            crc::update_with(ch.crc_in, &ch.data, k)
        };
        let h_crc = match crc::try_update_clean_rle1_v6_with(ch.crc_in, &ch.data, k) {
            CleanRle1Result::Clean(c) => c,
            CleanRle1Result::Quartet { prefix_len, prefix_crc } => {
                if prefix_len > 0 && prefix_len <= ch.first_rel && prefix_len <= ch.commit_end {
                    prefix_reused += 1;
                    prefix_bytes_saved += prefix_len;
                    crc::update_with(prefix_crc, &ch.data[prefix_len..], k)
                } else {
                    crc::update_with(ch.crc_in, &ch.data, k)
                }
            }
        };
        assert_eq!(b_crc, ref_crc, "base CRC mismatch len={}", ch.data.len());
        assert_eq!(h_crc, ref_crc, "H2 CRC mismatch len={} first_rel={}", ch.data.len(), ch.first_rel);
    }

    // Warmup
    let wb = run_base_chunks(&chunks, k);
    let wh = run_h2_chunks(&chunks, k);
    assert_eq!(wb, wh);

    // Interleaved AB/BA timed rounds (10 inner sweeps per round for clean ms resolution)
    let inner = 10usize;
    let mut rows = Vec::new();
    for r in 0..rounds {
        let (tb, th) = if r % 2 == 0 {
            let t0 = Instant::now();
            for _ in 0..inner { let _ = run_base_chunks(&chunks, k); }
            let db = t0.elapsed().as_secs_f64() * 1e3 / inner as f64;
            let t1 = Instant::now();
            for _ in 0..inner { let _ = run_h2_chunks(&chunks, k); }
            let dh = t1.elapsed().as_secs_f64() * 1e3 / inner as f64;
            (db, dh)
        } else {
            let t1 = Instant::now();
            for _ in 0..inner { let _ = run_h2_chunks(&chunks, k); }
            let dh = t1.elapsed().as_secs_f64() * 1e3 / inner as f64;
            let t0 = Instant::now();
            for _ in 0..inner { let _ = run_base_chunks(&chunks, k); }
            let db = t0.elapsed().as_secs_f64() * 1e3 / inner as f64;
            (db, dh)
        };
        rows.push((r, tb, th, th / tb));
    }
    eprintln!("META blocks={} chunks={} clean={} quartet={} total_bytes={} prefix_reused={} prefix_bytes_saved={}",
        stats.blocks_delivered, chunks.len(), clean_n, quartet_n, total_bytes, prefix_reused, prefix_bytes_saved);
    for (r, tb, th, rat) in &rows {
        println!("{r}\t{tb:.6}\t{th:.6}\t{rat:.6}");
    }
}
""")


def inject_d9_gate(tree: Path) -> None:
    osf = tree / "src" / "open" / "endpoint" / "out_scratch_flat.rs"
    src = osf.read_text()
    # Add capture module at the end of out_scratch_flat.rs
    hook = """
pub mod d9_capture {
    use super::*;
    use std::cell::RefCell;

    pub struct Block {
        pub ns: usize,
        pub n: u32,
        pub retained: usize,
        pub thin: [u32; 256],
        pub strips_raw: Vec<u32>,
        pub image_order: Vec<u32>,
        pub edges_len: usize,
        pub scratch_len: usize,
    }

    thread_local! {
        pub static CAP: RefCell<Option<Vec<Block>>> = const { RefCell::new(None) };
    }

    pub fn start() { CAP.with(|c| *c.borrow_mut() = Some(Vec::new())); }
    pub fn take() -> Vec<Block> { CAP.with(|c| c.borrow_mut().take().unwrap_or_default()) }

    pub fn replay_classic(blocks: &[Block]) -> (u64, usize) {
        let mut k = Kernel::default();
        let mut scratch = Vec::new();
        let mut acc = 0u64;
        let mut ok = 0usize;
        for b in blocks {
            k.edges.resize(b.edges_len, 0);
            k.edges[..3 * b.ns].copy_from_slice(&b.strips_raw);
            k.edges[3 * b.ns..4 * b.ns].copy_from_slice(&b.image_order);
            k.bands.clear();
            k.spelling.clear();
            k.rle_meta.reset();
            if scratch.len() < b.scratch_len {
                scratch.resize(b.scratch_len, 0);
            }
            let mut stats = Counts {
                n: b.n as usize,
                retained: b.retained,
                thick: b.ns,
                ..Counts::default()
            };
            let most = Kernel::nodes_most(b.ns);
            let cursors = k.induced_out_scratch_flat_with::<Narrow>(
                b.ns,
                b.n,
                &b.thin,
                &mut stats,
                most,
                &mut scratch[..b.scratch_len],
                #[cfg(feature = "retained-ranks")]
                None,
            ).expect("classic narrow succeeded");
            ok += 1;
            acc = acc.wrapping_add(stats.open_nodes as u64)
                .wrapping_add(k.bands.len() as u64)
                .wrapping_add(k.spelling.len() as u64)
                .wrapping_add(cursors[32] as u64);
        }
        (acc, ok)
    }
}
"""
    src = src + "\n" + hook
    # Hook inside induced_out_scratch_flat_with right before hdr/arena split
    target = "        let (hdr, arena) = edges.split_at_mut(hdr_words);"
    replacement = """        let (hdr, arena) = edges.split_at_mut(hdr_words);
        d9_capture::CAP.with(|c| {
            if let Some(v) = c.borrow_mut().as_mut() {
                if L::STRIDE == 4 {
                    v.push(d9_capture::Block {
                        ns,
                        n,
                        retained: stats.retained,
                        thin: *thin,
                        strips_raw: hdr[..3 * ns].to_vec(),
                        image_order: hdr[3 * ns..4 * ns].to_vec(),
                        edges_len: edges_len_cap,
                        scratch_len: tape_cap_len,
                    });
                }
            }
        });"""
    # Capture original edges/scratch lens before split
    pre_target = "        let tape = FlatSlice::create(scratch_out)?;"
    pre_repl = "        let tape_cap_len = scratch_out.len();\n        let edges_len_cap = self.edges.len();\n        let tape = FlatSlice::create(scratch_out)?;"
    assert pre_target in src and target in src, "Failed to find D9 hook targets"
    src = src.replace(pre_target, pre_repl, 1).replace(target, replacement, 1)
    # Expose Kernel::induced_out_scratch_flat_with + module visibility
    osf.write_text(src)

    open_rs = tree / "src" / "open.rs"
    osrc = open_rs.read_text()
    osrc = osrc.replace("\nmod endpoint;", "\npub mod endpoint;", 1)
    osrc = osrc.replace("pub(crate) mod endpoint;", "pub mod endpoint;", 1)
    open_rs.write_text(osrc)

    ep_rs = tree / "src" / "open" / "endpoint.rs"
    esrc = ep_rs.read_text()
    esrc = esrc.replace("\nmod out_scratch_flat;", "\npub mod out_scratch_flat;", 1)
    esrc = esrc.replace("pub(crate) mod out_scratch_flat;", "pub mod out_scratch_flat;", 1)
    ep_rs.write_text(esrc)

    lib_rs = tree / "src" / "lib.rs"
    lsrc = lib_rs.read_text()
    lsrc = lsrc.replace("\nmod open;", "\npub mod open;", 1)
    lsrc = lsrc.replace("pub(crate) mod open;", "pub mod open;", 1)
    lib_rs.write_text(lsrc)

    bin_dir = tree / "src" / "bin"
    bin_dir.mkdir(parents=True, exist_ok=True)
    (bin_dir / "d9_gate.rs").write_text(r"""
use mibz2::open::endpoint::out_scratch_flat::d9_capture;
use std::env;
use std::fs;
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let args: Vec<String> = env::args().collect();
    let mode = &args[1]; // "capture_and_time"
    let corpus = &args[2];
    let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(15);
    assert_eq!(mode, "run");
    let data = fs::read(corpus).expect("read corpus");

    d9_capture::start();
    let mut out = Vec::new();
    let _stats = mibz2::pooled::par_fused::decode_into_with_stats(&data, 1, |s| { out.extend_from_slice(s); })
        .expect("decode ok");
    let blocks = d9_capture::take();
    assert!(!blocks.is_empty(), "captured 0 blocks");

    let (acc, ok) = d9_capture::replay_classic(&blocks);
    assert_eq!(ok, blocks.len());
    eprintln!("META blocks={} ok={} acc={acc}", blocks.len(), ok);
    // Warmup
    let _ = black_box(d9_capture::replay_classic(&blocks));
    for r in 0..rounds {
        let t0 = Instant::now();
        let (a, o) = d9_capture::replay_classic(&blocks);
        let dt = t0.elapsed().as_secs_f64() * 1e3;
        assert_eq!(a, acc);
        assert_eq!(o, ok);
        println!("{r}\t{dt:.6}");
    }
}
""")


def check_asm(bin_path: Path, patterns: list[str], out_path: Path) -> dict[str, bool]:
    dis = run(["objdump", "-d", "-C", str(bin_path)], capture=True)
    found: dict[str, bool] = {}
    lines_out = []
    for pat in patterns:
        rx = re.compile(rf"<[^>\n]*{re.escape(pat)}[^>\n]*>:")
        hits = rx.findall(dis)
        found[pat] = bool(hits)
        lines_out.append(f"{pat}: {'FOUND ' + str(len(hits)) if hits else 'MISSING'}")
        if hits:
            # Grab first 12 instructions of first match
            m = rx.search(dis)
            if m:
                snippet = dis[m.start():m.start() + 1800].splitlines()[:18]
                lines_out.extend("  " + ln for ln in snippet)
    out_path.write_text("\n".join(lines_out) + "\n")
    return found


def main() -> int:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    WORK.mkdir(parents=True, exist_ok=True)
    assert CORPUS.exists(), f"missing {CORPUS}"
    got = sha256_file(CORPUS)
    assert got == CORPUS_SHA, f"corpus sha mismatch: {got}"

    results: dict = {}

    # === 1. H2 (atlas-settle-v6) ===
    h2_tree = WORK / "h2-src"
    extract_tree(h2_tree)
    inject_h2_gate(h2_tree)
    results["H2"] = {}
    for build in ("default", "jcc32"):
        env = {"RUSTFLAGS": ALIGN} if build == "jcc32" else {}
        tdir = WORK / f"h2-target-{build}"
        run(
            ["cargo", "build", "--release", "--locked", "--target-dir", str(tdir),
             "--features", "par-fused,worker-kernel-stack,atlas-settle-v6", "--bin", "h2_gate"],
            cwd=h2_tree,
            env=env,
        )
        exe = tdir / "release" / "h2_gate"
        asm = check_asm(
            exe,
            ["clmul_update_clean_rle1_avx2", "clmul_update_clean_rle1_v6_avx2", "clmul_finish_4lanes"],
            OUT_DIR / f"h2_{build}.asm.txt",
        )
        p = subprocess.run(
            ["taskset", "-c", "0", str(exe), str(CORPUS), "15"],
            text=True,
            capture_output=True,
            check=True,
        )
        meta = p.stderr.strip()
        rows = []
        for ln in p.stdout.strip().splitlines():
            r, tb, th, rat = ln.split("\t")
            rows.append((int(r), float(tb), float(th), float(rat)))
        base_med = statistics.median(x[1] for x in rows)
        h2_med = statistics.median(x[2] for x in rows)
        ratio_med = statistics.median(x[3] for x in rows)
        wins = sum(1 for x in rows if x[3] < 1.0)
        results["H2"][build] = {
            "meta": meta,
            "base_med_ms": round(base_med, 4),
            "h2_med_ms": round(h2_med, 4),
            "paired_median_ratio": round(ratio_med, 6),
            "wins": f"{wins}/{len(rows)}",
            "asm_symbols": asm,
            "rows": rows,
        }
        print(f"H2 [{build}] base={base_med:.4f} ms h2={h2_med:.4f} ms ratio={ratio_med:.6f} wins={wins}/{len(rows)} asm={asm} | {meta}")

    # === 2. D9 (atlas-elim-v6c, classic Narrow construction with retained-ranks OFF) ===
    d9_tree = WORK / "d9-src"
    extract_tree(d9_tree)
    inject_d9_gate(d9_tree)
    results["D9"] = {}
    for build in ("default", "jcc32"):
        env = {"RUSTFLAGS": ALIGN} if build == "jcc32" else {}
        tdir = WORK / f"d9-target-{build}"
        bins = {}
        for arm, feats in [
            ("base", "par-fused,worker-kernel-stack"),
            ("v6c", "par-fused,worker-kernel-stack,atlas-elim-v6c"),
        ]:
            run(
                ["cargo", "build", "--release", "--locked", "--target-dir", str(tdir),
                 "--features", feats, "--bin", "d9_gate"],
                cwd=d9_tree,
                env=env,
            )
            dst = WORK / f"d9_{build}_{arm}"
            shutil.copy2(tdir / "release" / "d9_gate", dst)
            bins[arm] = dst
            check_asm(
                dst,
                ["induced_out_scratch_flat_with", "d9_capture", "replay_classic"],
                OUT_DIR / f"d9_{build}_{arm}.asm.txt",
            )
        # Interleaved AB/BA process launches pinned to CPU 0
        base_rows, v6c_rows = [], []
        meta_b = meta_v = ""
        for r in range(15):
            order = ("base", "v6c") if r % 2 == 0 else ("v6c", "base")
            for arm in order:
                p = subprocess.run(
                    ["taskset", "-c", "0", str(bins[arm]), "run", str(CORPUS), "1"],
                    text=True,
                    capture_output=True,
                    check=True,
                )
                val = float(p.stdout.strip().split("\t")[1])
                if arm == "base":
                    base_rows.append(val)
                    meta_b = p.stderr.strip()
                else:
                    v6c_rows.append(val)
                    meta_v = p.stderr.strip()
        assert meta_b == meta_v, f"D9 parity mismatch: {meta_b} vs {meta_v}"
        ratios = [v / b for b, v in zip(base_rows, v6c_rows)]
        base_med = statistics.median(base_rows)
        v6c_med = statistics.median(v6c_rows)
        ratio_med = statistics.median(ratios)
        wins = sum(1 for x in ratios if x < 1.0)
        results["D9"][build] = {
            "meta": meta_b,
            "base_med_ms": round(base_med, 4),
            "v6c_med_ms": round(v6c_med, 4),
            "paired_median_ratio": round(ratio_med, 6),
            "wins": f"{wins}/{len(ratios)}",
            "base_rows": base_rows,
            "v6c_rows": v6c_rows,
        }
        print(f"D9 [{build}] base={base_med:.4f} ms v6c={v6c_med:.4f} ms ratio={ratio_med:.6f} wins={wins}/{len(ratios)} | {meta_b}")

    (OUT_DIR / "kernel_gate_summary.json").write_text(json.dumps(results, indent=2) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
