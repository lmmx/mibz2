#!/usr/bin/env python3
"""Build, verify, and benchmark Neon 5 vs Carbon 5 vs Stock (OSF) in default and JCC-32B builds."""
import hashlib
import json
import os
import resource
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BUILD_DIR = ROOT / "target" / "probe-cons-coord"
RESULTS_DIR = HERE / "results"
CORPORA_DIR = Path("/home/antigravity/.gemini/jetski/brain/dfffd294ce575297a10966bcbe0eac48/scratch/corpora")

ARMS = [
    ("stock", []),
    ("c5a_cons", ["--cfg", "arm_c5a_cons"]),
    ("c5a_cons_dedup", ["--cfg", "arm_c5a_cons_dedup"]),
    ("c5b_implicit_gap", ["--cfg", "arm_c5b_implicit_gap"]),
    ("n5_coord_lazy", ["--cfg", "arm_n5_coord_lazy"]),
]

BUILDS = [
    ("default", []),
    (
        "jcc32",
        [
            "-C",
            "llvm-args=-x86-align-branch-boundary=32",
            "-C",
            "llvm-args=-x86-align-branch=fused+jcc+jmp",
        ],
    ),
]

DRIVER_RS = r"""
#![forbid(unsafe_code)]
use std::hint::black_box;
use std::io::Read;
use std::sync::Arc;
use std::time::Instant;

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args[1].as_str();
    let path = &args[2];
    let data: Arc<[u8]> = Arc::from(std::fs::read(path).expect("read corpus"));

    if mode == "verify" {
        let seq = mibz2::decode(&data).expect("seq decode failed");
        let h = fnv1a64(&seq);
        let par = mibz2::decode_parallel(&data, 4).expect("decode_parallel(4) failed");
        assert_eq!(par.len(), seq.len(), "par len mismatch");
        assert_eq!(par, seq, "par bytes mismatch");
        let mut r = mibz2::BzReader::parallel_in_memory_as(Arc::clone(&data), 4, Some(4));
        let mut pool = Vec::with_capacity(seq.len());
        r.read_to_end(&mut pool).expect("pool read failed");
        assert_eq!(pool, seq, "pool bytes mismatch");
        // Malformed input checks
        assert!(mibz2::decode(&data[..data.len() / 2]).is_err(), "truncated accepted");
        assert!(mibz2::decode_parallel(&data[..data.len() / 2], 4).is_err(), "truncated par accepted");
        let mut bad = data.to_vec();
        let last = bad.len() - 1;
        bad[last] ^= 0xFF;
        assert!(mibz2::decode(&bad).is_err(), "bad crc accepted");
        assert!(mibz2::decode_parallel(&bad, 4).is_err(), "bad crc par accepted");
        assert!(mibz2::decode(b"BZh9notvalid").is_err(), "corrupt magic accepted");
        println!("VERIFY\t{}\t{:#018x}", seq.len(), h);
        return;
    }

    let route = args[3].as_str();
    let reps: usize = args[4].parse().unwrap();

    // Warm up allocator/cache only if requested? No: charge fresh memory every call!
    let t0 = Instant::now();
    let mut total_bytes = 0usize;
    let mut chk = 0u64;
    for _ in 0..reps {
        match route {
            "seq" => {
                let out = mibz2::decode(&data).expect("seq");
                total_bytes += out.len();
                chk ^= out[0] as u64 ^ (out[out.len() - 1] as u64);
                black_box(out);
            }
            "whole4" => {
                let out = mibz2::decode_parallel(&data, 4).expect("whole4");
                total_bytes += out.len();
                chk ^= out[0] as u64 ^ (out[out.len() - 1] as u64);
                black_box(out);
            }
            "stage" => {
                let out = mibz2::decode(&data).expect("stage");
                total_bytes += out.len();
                chk ^= out[0] as u64 ^ (out[out.len() - 1] as u64);
                black_box(out);
            }
            _ => panic!("unknown route {route}"),
        }
    }
    let wall_ns = t0.elapsed().as_nanos() as u64;
    let (ind_ns, ind_calls) = mibz2::probe_induced_stats();
    println!("RUN\t{route}\t{reps}\t{total_bytes}\t{wall_ns}\t{ind_ns}\t{ind_calls}\t{chk}");
}
"""

HOOK_FN = r"""
pub static PROBE_INDUCED_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static PROBE_INDUCED_CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn probe_induced_stats() -> (u64, u64) {
    (
        PROBE_INDUCED_NS.load(std::sync::atomic::Ordering::Relaxed),
        PROBE_INDUCED_CALLS.load(std::sync::atomic::Ordering::Relaxed),
    )
}
"""

DISPATCH_REPLACEMENT = r"""    pub(in crate::open) fn induced_out_scratch_flat(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        #[cfg(stage_timer)]
        let __probe_t0 = std::time::Instant::now();
        let __res = {
            #[cfg(arm_c5a_cons)]
            {
                let _ = scratch_out;
                probe_arms::run_c5a_cons::<false>(self, ns, n, thin, stats)
            }
            #[cfg(arm_c5a_cons_dedup)]
            {
                let _ = scratch_out;
                probe_arms::run_c5a_cons::<true>(self, ns, n, thin, stats)
            }
            #[cfg(arm_c5b_implicit_gap)]
            {
                let _ = scratch_out;
                probe_arms::run_c5b_implicit_gap::<false>(self, ns, n, thin, stats)
            }
            #[cfg(arm_c5b_implicit_gap_dedup)]
            {
                let _ = scratch_out;
                probe_arms::run_c5b_implicit_gap::<true>(self, ns, n, thin, stats)
            }
            #[cfg(arm_n5_coord_lazy)]
            {
                let _ = scratch_out;
                probe_arms::run_n5_coord_lazy(self, ns, n, thin, stats)
            }
            #[cfg(not(any(
                arm_c5a_cons,
                arm_c5a_cons_dedup,
                arm_c5b_implicit_gap,
                arm_c5b_implicit_gap_dedup,
                arm_n5_coord_lazy
            )))]
            {
                self.rle_meta.reset();
                let most = Self::nodes_most(ns);
                let res = if self.wide(ns) {
                    self.induced_out_scratch_flat_with::<Wide>(ns, n, thin, stats, most, scratch_out)
                } else {
                    self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)
                };
                match res {
                    Some(cursors) => cursors,
                    None => {
                        self.rle_meta.reset();
                        self.bands.clear();
                        self.spelling.clear();
                        self.induced_inline_short(ns, n, thin, stats)
                    }
                }
            }
        };
        #[cfg(stage_timer)]
        {
            crate::PROBE_INDUCED_NS.fetch_add(
                __probe_t0.elapsed().as_nanos() as u64,
                std::sync::atomic::Ordering::Relaxed,
            );
            crate::PROBE_INDUCED_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        __res
    }"""


def setup_overlay():
    if BUILD_DIR.exists():
        shutil.rmtree(BUILD_DIR)
    BUILD_DIR.mkdir(parents=True)
    shutil.copy2(ROOT / "Cargo.toml", BUILD_DIR / "Cargo.toml")
    shutil.copy2(ROOT / "Cargo.lock", BUILD_DIR / "Cargo.lock")
    shutil.copytree(ROOT / "src", BUILD_DIR / "src")

    # Remove python/examples/benches sections from Cargo.toml if needed? No, just add [[bin]] driver
    cargo_toml = (BUILD_DIR / "Cargo.toml").read_text()
    # Strip [[example]] / [[bench]] / [[test]] entries that reference missing dirs
    lines = cargo_toml.splitlines()
    out_lines = []
    skip = False
    for line in lines:
        s = line.strip()
        if s.startswith("[[example]]") or s.startswith("[[bench]]") or s.startswith("[[test]]"):
            skip = True
            continue
        if skip and s.startswith("["):
            skip = False
        if not skip:
            out_lines.append(line)
    out_lines.append("")
    out_lines.append("[[bin]]")
    out_lines.append('name = "probe_driver"')
    out_lines.append('path = "src/bin/probe_driver.rs"')
    (BUILD_DIR / "Cargo.toml").write_text("\n".join(out_lines) + "\n")

    # Add probe_driver.rs
    bin_dir = BUILD_DIR / "src" / "bin"
    bin_dir.mkdir(parents=True, exist_ok=True)
    (bin_dir / "probe_driver.rs").write_text(DRIVER_RS)

    # Add PROBE_INDUCED_NS hook to src/lib.rs
    lib_rs = (BUILD_DIR / "src" / "lib.rs").read_text()
    (BUILD_DIR / "src" / "lib.rs").write_text(lib_rs + "\n" + HOOK_FN + "\n")

    # Patch src/open/endpoint/out_scratch_flat.rs
    osf_path = BUILD_DIR / "src" / "open" / "endpoint" / "out_scratch_flat.rs"
    osf = osf_path.read_text()
    target = """    pub(in crate::open) fn induced_out_scratch_flat(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        self.rle_meta.reset();
        let most = Self::nodes_most(ns);
        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_with::<Wide>(ns, n, thin, stats, most, scratch_out)
        } else {
            self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)
        };
        match res {
            Some(cursors) => cursors,
            None => {
                self.rle_meta.reset();
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        }
    }"""
    assert target in osf, "Failed to locate induced_out_scratch_flat target in out_scratch_flat.rs"
    arms_code = (HERE / "arms.rs").read_text()
    osf = osf.replace(target, DISPATCH_REPLACEMENT, 1) + "\n" + arms_code + "\n"
    osf_path.write_text(osf)


def build_bin(arm_name, arm_flags, build_name, build_flags, stage_timer=False, force=False):
    bins_dir = BUILD_DIR / "bins"
    bins_dir.mkdir(parents=True, exist_ok=True)
    suffix = "_stage" if stage_timer else ""
    dest = bins_dir / f"{arm_name}_{build_name}{suffix}"
    if dest.exists() and not force:
        print(f"Reusing existing {dest.name}", flush=True)
        return dest
    env = os.environ.copy()
    flags = list(build_flags) + list(arm_flags)
    if stage_timer:
        flags += ["--cfg", "stage_timer"]
    env["RUSTFLAGS"] = " ".join(flags)
    tdir = BUILD_DIR / f"t_{build_name}{suffix}"
    cmd = [
        "cargo",
        "build",
        "--release",
        "--bin",
        "probe_driver",
        "--target-dir",
        str(tdir),
    ]
    print(f"Building {dest.name} ...", flush=True)
    subprocess.run(cmd, cwd=BUILD_DIR, env=env, check=True)
    shutil.copy2(tdir / "release" / "probe_driver", dest)
    return dest


def run_timed(exe, args):
    """Run subprocess and collect exact wall_ns, user_ms, sys_ms, max_rss_kb via os.wait4."""
    p = subprocess.Popen(
        [str(exe), *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    _, status, rusage = os.wait4(p.pid, 0)
    out = p.stdout.read()
    err = p.stderr.read()
    if status != 0:
        raise RuntimeError(f"{exe} failed (status={status}): {err}")
    user_ms = rusage.ru_utime * 1000.0
    sys_ms = rusage.ru_stime * 1000.0
    rss_kb = rusage.ru_maxrss
    return out.strip(), user_ms, sys_ms, rss_kb


def main():
    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    force = "--rebuild" in sys.argv
    if force or not (BUILD_DIR / "Cargo.toml").exists():
        setup_overlay()

    # Build all arms for default and jcc32 (with stage_timer enabled: 233 Instant calls = ~5 us, negligible!)
    bins = {}
    for build_name, build_flags in BUILDS:
        for arm_name, arm_flags in ARMS:
            bins[(arm_name, build_name)] = build_bin(
                arm_name, arm_flags, build_name, build_flags, stage_timer=True, force=force
            )

    corpora = [
        ("wikidata", CORPORA_DIR / "wikidata.bz2", 1, 1),
        ("struct_csv", CORPORA_DIR / "struct_csv.bz2", 3, 3),
        ("rust_src", CORPORA_DIR / "rust_src.bz2", 3, 3),
    ]

    # 1. Exactness + CRC + malformed-input verification across all corpora and arms
    print("\n=== VERIFICATION ===", flush=True)
    for cname, cpath, _, _ in corpora:
        ref = None
        for build_name, _ in BUILDS:
            for arm_name, _ in ARMS:
                out, _, _, _ = run_timed(bins[(arm_name, build_name)], ["verify", str(cpath)])
                if ref is None:
                    ref = out
                else:
                    assert out == ref, f"MISMATCH on {cname} {arm_name}/{build_name}: {out} != {ref}"
        print(f"PASS {cname}: {ref} (all {len(ARMS)*len(BUILDS)} binaries exact + malformed checks)", flush=True)

    # 2. Paired interleaved timing rounds
    rounds = 5
    raw_path = RESULTS_DIR / "stage2_v2_raw.tsv"
    rows = []
    with open(raw_path, "w") as f:
        f.write("corpus\tbuild\troute\tround\tarm\twall_ms\tind_ms\tind_calls\tuser_ms\tsys_ms\tcpu_ms\trss_kb\n")
        for cname, cpath, reps_seq, reps_par in corpora:
            for build_name, _ in BUILDS:
                for route, reps in [("seq", reps_seq), ("whole4", reps_par)]:
                    print(f"\n--- Benchmarking {cname} | {build_name} | {route} (reps={reps}, rounds={rounds}) ---", flush=True)
                    arm_names = [a for a, _ in ARMS]
                    for r in range(rounds):
                        order = arm_names if r % 2 == 0 else list(reversed(arm_names))
                        for arm_name in order:
                            out, user_ms, sys_ms, rss_kb = run_timed(
                                bins[(arm_name, build_name)],
                                ["run", str(cpath), route, str(reps)],
                            )
                            parts = out.split("\t")
                            wall_ms = int(parts[4]) / 1e6 / reps
                            ind_ms = int(parts[5]) / 1e6 / reps
                            ind_calls = int(parts[6]) // reps
                            u_ms = user_ms / reps
                            s_ms = sys_ms / reps
                            c_ms = u_ms + s_ms
                            rec = (cname, build_name, route, r, arm_name, wall_ms, ind_ms, ind_calls, u_ms, s_ms, c_ms, rss_kb)
                            rows.append(rec)
                            f.write(
                                f"{cname}\t{build_name}\t{route}\t{r}\t{arm_name}\t"
                                f"{wall_ms:.3f}\t{ind_ms:.3f}\t{ind_calls}\t"
                                f"{u_ms:.3f}\t{s_ms:.3f}\t{c_ms:.3f}\t{rss_kb}\n"
                            )
                            f.flush()

    # 3. Print summary table
    print("\n=== SUMMARY (V2 Medians across 5 paired rounds) ===", flush=True)
    summary_lines = []
    hdr = f"{'corpus':<11} {'build':<8} {'route':<7} {'arm':<20} {'ind_ms':>8} {'ind_rat':>8} {'wall_ms':>8} {'w_rat':>8} {'cpu_ms':>8} {'c_rat':>8} {'rss_MiB':>8} {'calls':>6}"
    print(hdr)
    summary_lines.append(hdr)
    for cname, _, _, _ in corpora:
        for build_name, _ in BUILDS:
            for route in ["seq", "whole4"]:
                sub = [x for x in rows if x[0] == cname and x[1] == build_name and x[2] == route]
                base = [x for x in sub if x[4] == "stock"]
                b_ind = statistics.median([x[6] for x in base])
                b_wall = statistics.median([x[5] for x in base])
                b_cpu = statistics.median([x[10] for x in base])
                for arm_name, _ in ARMS:
                    ar = [x for x in sub if x[4] == arm_name]
                    m_ind = statistics.median([x[6] for x in ar])
                    m_wall = statistics.median([x[5] for x in ar])
                    m_cpu = statistics.median([x[10] for x in ar])
                    m_rss = statistics.median([x[11] for x in ar]) / 1024.0
                    calls = ar[0][7]
                    i_rat = m_ind / b_ind if b_ind > 0 else 1.0
                    w_rat = m_wall / b_wall if b_wall > 0 else 1.0
                    c_rat = m_cpu / b_cpu if b_cpu > 0 else 1.0
                    line = (
                        f"{cname:<11} {build_name:<8} {route:<7} {arm_name:<20} "
                        f"{m_ind:8.2f} {i_rat:8.4f} {m_wall:8.2f} {w_rat:8.4f} "
                        f"{m_cpu:8.2f} {c_rat:8.4f} {m_rss:8.1f} {calls:6d}"
                    )
                    print(line)
                    summary_lines.append(line)
    (RESULTS_DIR / "stage2_v2_summary.txt").write_text("\n".join(summary_lines) + "\n")
    print(f"\nSaved raw TSV to {raw_path} and summary to {RESULTS_DIR / 'stage2_v2_summary.txt'}")


if __name__ == "__main__":
    main()
