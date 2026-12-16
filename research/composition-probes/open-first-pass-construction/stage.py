#!/usr/bin/env python3
"""Isolated overlay stager & builder for decoder-composition--open-first-pass-construction.

Copies root `src/` into `target/open-first-pass-construction/<arm>/` with zero modifications
to repository `src/` or `Cargo.toml`.
"""

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
PROBE = Path(__file__).resolve().parent
STAGE_ROOT = ROOT / "target" / "open-first-pass-construction"

CARGO_TOML = """[package]
name = "mibz2"
version = "0.5.28"
edition = "2021"

[lib]
crate-type = ["rlib"]
name = "mibz2"

[features]
default = ["out-scratch-flat", "pooled-division"]
pooled-division = []
out-scratch-flat = []
compact-flat = []
python = []
trace = []
memory-lever = []
wait-stats = []
walk-stats = []
dose = []
phase-counters = []
induction-trace = []
grammar-replay = []
owned-writer = []
moonshot = []
census = []
a6b-endpoint-redesign = []
mtf-fold = []
ideal-construction = []
ideal-delivery = []
ideal-mtf = []
ideal-rle1 = []
scan-oracle = []
ideal-parts = []
ofp-meter = []

[[bin]]
name = "driver"
path = "src/bin/driver.rs"

[dev-dependencies]
bzip2 = { features = ["static"], version = "0.4" }

[profile.release]
opt-level = 3
codegen-units = 1
lto = "fat"
debug = "line-tables-only"
"""


def replace_once(text: str, old: str, new: str, label: str = "") -> str:
    """Replace exactly one occurrence of `old` with `new`, raising on mismatch."""
    n = text.count(old)
    if n != 1:
        raise RuntimeError(f"Expected 1 occurrence of {label or old[:60]!r}, found {n}")
    return text.replace(old, new, 1)


def apply_meter(src: Path) -> None:
    """Add Stage 0 structural census & fine-grained stage timing behind `cfg(feature = "ofp-meter")`."""
    lib_rs = src / "lib.rs"
    txt = lib_rs.read_text()
    meter_mod = """
#[cfg(feature = "ofp-meter")]
pub mod ofp_meter {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    // 0: runs_front, 1: out_resize, 2: rec_inj, 3: pass1, 4: induced, 5: wire,
    // 6: tour_chase, 7: tour_spell, 8: rle_crc, 9: open_blocks, 10: total_m,
    // 11: total_ns, 12: total_records, 13: total_chunks, 14: active_bytes_sum,
    // 15: lt16_bytes_sum, 16: lt32_bytes_sum, 17: lt64_bytes_sum, 18: ge1008_bytes_sum,
    // 19: evac_blocks, 20: evac_codes, 21: edges_hash_xor, 22: resize_grown_bytes,
    // 23: push_slow_calls, 24: flat_fallbacks, 25: total_n
    static C: [AtomicU64; 26] = [const { AtomicU64::new(0) }; 26];
    static W_HIST: [AtomicU64; 18] = [const { AtomicU64::new(0) }; 18]; // 1..=16, 17 = >16
    static T_HIST: [AtomicU64; 18] = [const { AtomicU64::new(0) }; 18];

    #[inline(always)]
    pub fn add(idx: usize, v: u64) { C[idx].fetch_add(v, Relaxed); }
    #[inline(always)]
    pub fn xor_hash(h: u64) { C[21].fetch_xor(h, Relaxed); }
    #[inline(always)]
    pub fn add_w(w: u32) {
        let idx = if w <= 16 { w as usize } else { 17 };
        W_HIST[idx].fetch_add(1, Relaxed);
        T_HIST[idx].fetch_add(w as u64, Relaxed);
    }
    pub fn reset() {
        for x in &C { x.store(0, Relaxed); }
        for x in &W_HIST { x.store(0, Relaxed); }
        for x in &T_HIST { x.store(0, Relaxed); }
    }
    pub fn print() {
        let names = [
            "runs_front_ns", "out_resize_ns", "rec_inj_ns", "pass1_ns",
            "induced_ns", "wire_ns", "tour_chase_ns", "tour_spell_ns",
            "rle_crc_ns", "open_blocks", "total_m", "total_ns",
            "total_records", "total_chunks", "active_bytes_sum", "lt16_bytes_sum",
            "lt32_bytes_sum", "lt64_bytes_sum", "ge1008_bytes_sum", "evac_blocks",
            "evac_codes", "edges_hash_xor", "resize_grown_bytes", "push_slow_calls",
            "flat_fallbacks", "total_n",
        ];
        for (i, name) in names.iter().enumerate() {
            let v = C[i].load(Relaxed);
            if name.ends_with("_ns") {
                println!("METER\t{name}\t{v}\t{:.3} ms", v as f64 / 1e6);
            } else if *name == "edges_hash_xor" {
                println!("METER\t{name}\t0x{v:016x}");
            } else {
                println!("METER\t{name}\t{v}");
            }
        }
        for w in 1..=17 {
            let cnt = W_HIST[w].load(Relaxed);
            let rows = T_HIST[w].load(Relaxed);
            if cnt > 0 {
                println!("WHIST\t{w}\t{cnt}\t{rows}");
            }
        }
    }
}
#[cfg(feature = "ofp-meter")]
pub fn ofp_print_meter() { ofp_meter::print(); }
#[cfg(feature = "ofp-meter")]
pub fn ofp_reset_meter() { ofp_meter::reset(); }
"""
    txt = txt + meter_mod
    txt = replace_once(
        txt,
        '        #[cfg(not(feature = "ideal-mtf"))]\n        if s.inverse.reads_runs() && runs::takes_runs_compact(b) {\n            Some(runs::front_compact(b, &mut s.runs, k)?)',
        """        #[cfg(not(feature = "ideal-mtf"))]
        if s.inverse.reads_runs() && runs::takes_runs_compact(b) {
            #[cfg(feature = "ofp-meter")]
            let t_rf = std::time::Instant::now();
            let n = runs::front_compact(b, &mut s.runs, k)?;
            #[cfg(feature = "ofp-meter")]
            ofp_meter::add(0, t_rf.elapsed().as_nanos() as u64);
            Some(n)""",
        "runs::front_compact",
    )
    txt = replace_once(
        txt,
        '        #[cfg(any(test, feature = "trace"))]\n        let ll_before = s.ll.as_ptr();\n        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);',
        """        #[cfg(any(test, feature = "trace"))]
        let ll_before = s.ll.as_ptr();
        #[cfg(feature = "ofp-meter")]
        let t_rle = std::time::Instant::now();
        let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);
        #[cfg(feature = "ofp-meter")]
        ofp_meter::add(8, t_rle.elapsed().as_nanos() as u64);""",
        "unrle_in_place",
    )
    lib_rs.write_text(txt)

    # Instrument open.rs
    open_rs = src / "open.rs"
    ot = open_rs.read_text()
    ot = replace_once(
        ot,
        "        // the walk's buffer, `n` bytes and its copies' 16: the queues' until the walk\n        out.resize(n as usize + INLINE, 0);",
        """        // the walk's buffer, `n` bytes and its copies' 16: the queues' until the walk
        #[cfg(feature = "ofp-meter")]
        let (t_res, prev_len) = (std::time::Instant::now(), out.len());
        out.resize(n as usize + INLINE, 0);
        #[cfg(feature = "ofp-meter")]
        {
            crate::ofp_meter::add(1, t_res.elapsed().as_nanos() as u64);
            crate::ofp_meter::add(22, (n as usize + INLINE).saturating_sub(prev_len) as u64);
        }""",
        "out.resize",
    )
    ot = replace_once(
        ot,
        "        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {",
        """        #[cfg(feature = "ofp-meter")]
        let t_p1 = std::time::Instant::now();
        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {""",
        "pass1 start",
    )
    ot = replace_once(
        ot,
        "        if over || f.m > cap.m || ns > cap.strips {",
        """        #[cfg(feature = "ofp-meter")]
        {
            crate::ofp_meter::add(3, t_p1.elapsed().as_nanos() as u64);
            if !(over || f.m > cap.m || ns > cap.strips) {
                crate::ofp_meter::add(9, 1);
                crate::ofp_meter::add(10, f.m as u64);
                crate::ofp_meter::add(11, ns as u64);
                crate::ofp_meter::add(12, records.len() as u64);
                crate::ofp_meter::add(25, n as u64);
                crate::ofp_meter::add(13, heads.used_chunks_raw() as u64);
                let (mut act, mut l16, mut l32, mut l64, mut g1k) = (0u64, 0, 0, 0, 0);
                for &th in &f.thin {
                    if th > 0 {
                        act += 1;
                        if th < 16 { l16 += 1; }
                        if th < 32 { l32 += 1; }
                        if th < 64 { l64 += 1; }
                        if th >= 1008 { g1k += 1; }
                    }
                }
                crate::ofp_meter::add(14, act);
                crate::ofp_meter::add(15, l16);
                crate::ofp_meter::add(16, l32);
                crate::ofp_meter::add(17, l64);
                crate::ofp_meter::add(18, g1k);
                for &rec in records {
                    crate::ofp_meter::add_w(u32::from(rec & 0xFF));
                }
            }
        }
        if over || f.m > cap.m || ns > cap.strips {""",
        "pass1 end",
    )
    ot = replace_once(
        ot,
        "        let mut cursors = if INDUCE {",
        """        #[cfg(feature = "ofp-meter")]
        let t_ind = std::time::Instant::now();
        let mut cursors = if INDUCE {""",
        "induce start",
    )
    ot = replace_once(
        ot,
        "        stats.bands = self.bands.len();",
        """        #[cfg(feature = "ofp-meter")]
        crate::ofp_meter::add(4, t_ind.elapsed().as_nanos() as u64);
        stats.bands = self.bands.len();""",
        "induce end",
    )
    ot = replace_once(
        ot,
        "        } else if QUEUE {\n            wire_fwd_edges::<CHUNK, STRIDE>(",
        """        } else if QUEUE {
            #[cfg(feature = "ofp-meter")]
            let t_wire = std::time::Instant::now();
            wire_fwd_edges::<CHUNK, STRIDE>(""",
        "wire start",
    )
    ot = replace_once(
        ot,
        "                &mut self.extra,\n            );\n        } else {",
        """                &mut self.extra,
            );
            #[cfg(feature = "ofp-meter")]
            {
                crate::ofp_meter::add(5, t_wire.elapsed().as_nanos() as u64);
                let mut h = 0xcbf29ce484222325u64 ^ (m as u64);
                for &e in &self.edges[..m as usize] {
                    h ^= e as u64;
                    h = h.wrapping_mul(0x100000001b3);
                }
                crate::ofp_meter::xor_hash(h);
            }
        } else {""",
        "wire end",
    )
    ot = replace_once(
        ot,
        "                records_injective(recs),",
        """                {
                    #[cfg(feature = "ofp-meter")]
                    let t_inj = std::time::Instant::now();
                    let r_inj = records_injective(recs);
                    #[cfg(feature = "ofp-meter")]
                    crate::ofp_meter::add(2, t_inj.elapsed().as_nanos() as u64);
                    r_inj
                },""",
        "records_injective",
    )
    open_rs.write_text(ot)

    # Expose used_chunks_raw + push_slow count in outq.rs
    outq_rs = src / "open" / "outq.rs"
    qt = outq_rs.read_text()
    qt = replace_once(
        qt,
        "    pub(super) fn free_offset(&self, stride: usize) -> usize {",
        """    #[cfg(feature = "ofp-meter")]
    pub(super) fn used_chunks_raw(&self) -> u32 { self.used_chunks }
    pub(super) fn free_offset(&self, stride: usize) -> usize {""",
        "used_chunks_raw",
    )
    qt = replace_once(
        qt,
        "        if self.over || m + w > self.limit {\n            self.over = true;\n            return;\n        }\n        let mut left = w;\n        while left > 0 {\n            let s = slots[a];",
        """        #[cfg(feature = "ofp-meter")]
        crate::ofp_meter::add(23, 1);
        if self.over || m + w > self.limit {
            self.over = true;
            return;
        }
        let mut left = w;
        while left > 0 {
            let s = slots[a];""",
        "push_slow count",
    )
    outq_rs.write_text(qt)

    # Instrument out_scratch_flat.rs fallback
    osf_rs = src / "open" / "endpoint" / "out_scratch_flat.rs"
    ft = osf_rs.read_text()
    ft = replace_once(
        ft,
        "            None => {\n                self.bands.clear();",
        """            None => {
                #[cfg(feature = "ofp-meter")]
                crate::ofp_meter::add(24, 1);
                self.bands.clear();""",
        "flat fallback",
    )
    osf_rs.write_text(ft)

    # Instrument out_tail_tour.rs
    tour_rs = src / "open" / "out_tail_tour.rs"
    tt = tour_rs.read_text()
    tt = replace_once(
        tt,
        "        let phase1 = self.run_out_u16_v2(",
        """        #[cfg(feature = "ofp-meter")]
        let t_ch = std::time::Instant::now();
        let phase1 = self.run_out_u16_v2(""",
        "chase start",
    )
    tt = replace_once(
        tt,
        "        for (a, e) in at.into_iter().zip(initial) {",
        """        #[cfg(feature = "ofp-meter")]
        crate::ofp_meter::add(6, t_ch.elapsed().as_nanos() as u64);
        for (a, e) in at.into_iter().zip(initial) {""",
        "chase end",
    )
    tt = replace_once(
        tt,
        "        let ok = self.spell_out_u16_v2::<FLAT_LONG>(",
        """        #[cfg(feature = "ofp-meter")]
        let t_sp = std::time::Instant::now();
        let ok = self.spell_out_u16_v2::<FLAT_LONG>(""",
        "spell start",
    )
    tt = replace_once(
        tt,
        "        if !ok {",
        """        #[cfg(feature = "ofp-meter")]
        crate::ofp_meter::add(7, t_sp.elapsed().as_nanos() as u64);
        if !ok {""",
        "spell end",
    )
    tt = replace_once(
        tt,
        "        pos\n    }\n\n    #[inline(never)]\n    #[allow(clippy::too_many_arguments)]\n    fn spell_out_u16_v2",
        """        #[cfg(feature = "ofp-meter")]
        {
            crate::ofp_meter::add(19, 1);
            crate::ofp_meter::add(20, pos as u64);
        }
        pos
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn spell_out_u16_v2""",
        "evac meter",
    )
    tour_rs.write_text(tt)


def stage_arm(
    arm: str, meter: bool = False, jcc: bool = False, fast: bool = False, reuse: bool = False
) -> Path:
    """Stage and build an isolated arm crate under `target/open-first-pass-construction`."""
    suffix = ("_meter" if meter else "") + ("_jcc" if jcc else "") + ("_fast" if fast else "")
    target_dir = STAGE_ROOT / f"target_{arm}{suffix}"
    exe = target_dir / "release" / "driver"
    if reuse and exe.exists():
        return exe
    dst = STAGE_ROOT / f"{arm}{suffix}"
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    shutil.copytree(ROOT / "src", dst / "src")
    (dst / "src" / "bin").mkdir(parents=True, exist_ok=True)
    shutil.copy2(PROBE / "driver.rs", dst / "src" / "bin" / "driver.rs")
    toml = CARGO_TOML
    if fast:
        toml = toml.replace('codegen-units = 1\nlto = "fat"', "codegen-units = 8\nlto = false")
    (dst / "Cargo.toml").write_text(toml)

    if meter:
        apply_meter(dst / "src")

    # Apply arm-specific patches here as we develop them
    if arm != "c0":
        sys.path.insert(0, str(PROBE))
        import patches  # local probe patches module

        patches.apply(arm, dst / "src")

    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = str(target_dir)
    if jcc:
        env["RUSTFLAGS"] = (
            "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
        )
    cmd = ["cargo", "build", "--release", "--bin", "driver"]
    if meter:
        cmd += ["--features", "ofp-meter"]
    subprocess.run(cmd, cwd=dst, env=env, check=True)
    return exe


def main():
    """CLI entrypoint to stage and build one arm overlay."""
    ap = argparse.ArgumentParser()
    ap.add_argument("arm")
    ap.add_argument("--meter", action="store_true")
    ap.add_argument("--jcc", action="store_true")
    ap.add_argument("--fast", action="store_true")
    ap.add_argument("--reuse", action="store_true")
    args = ap.parse_args()
    exe = stage_arm(args.arm, meter=args.meter, jcc=args.jcc, fast=args.fast, reuse=args.reuse)
    print(exe)


if __name__ == "__main__":
    main()
