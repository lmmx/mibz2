#!/usr/bin/env python3
"""Fast phase-breakdown diagnostic (setup vs elim vs seal + structural census) for stock, c5a, c5b, n5."""
import os
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DIAG_DIR = ROOT / "target" / "probe-diag"
CORPUS = Path("/home/antigravity/.gemini/jetski/brain/dfffd294ce575297a10966bcbe0eac48/scratch/corpora/wikidata.bz2")

# Let's check using `probe-cons-coord` overlay directly with lto=off for 3-second compiles!
def main():
    if DIAG_DIR.exists():
        shutil.rmtree(DIAG_DIR)
    shutil.copytree(ROOT / "target" / "probe-cons-coord", DIAG_DIR, ignore=shutil.ignore_patterns("bins", "t_*", "target"))
    # Turn off LTO for fast diagnostic build (note: we only use this to see where the 160 ms goes!)
    ct = (DIAG_DIR / "Cargo.toml").read_text()
    ct = ct.replace('lto = "fat"', 'lto = "off"')
    (DIAG_DIR / "Cargo.toml").write_text(ct)

    # Add phase counters to lib.rs
    lib_rs = (DIAG_DIR / "src" / "lib.rs").read_text()
    lib_rs += """
pub static P_SETUP_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static P_ELIM_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static P_SEAL_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static P_SORT_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static P_NODES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static P_STEPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static P_CONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static P_BANDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static P_SHORT_CODES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static P_LONG_CODES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static P_TRACE_STEPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static P_DYNAMIC_SPLITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
"""
    (DIAG_DIR / "src" / "lib.rs").write_text(lib_rs)

    # Instrument driver to print phase counters
    drv = (DIAG_DIR / "src" / "bin" / "probe_driver.rs").read_text()
    drv = drv.replace(
        'println!("RUN\\t{route}\\t{reps}\\t{total_bytes}\\t{wall_ns}\\t{ind_ns}\\t{ind_calls}\\t{chk}");',
        '''use std::sync::atomic::Ordering::Relaxed;
    println!("DIAG\\tind={:.2}ms\\tsetup={:.2}ms\\telim={:.2}ms\\tsort={:.2}ms\\tseal={:.2}ms\\tnodes={}\\tsteps={}\\tcons={}\\tsplits={}\\tbands={}\\tshort_codes={}\\tlong_codes={}\\ttrace_steps={}",
        ind_ns as f64 / 1e6,
        mibz2::P_SETUP_NS.load(Relaxed) as f64 / 1e6,
        mibz2::P_ELIM_NS.load(Relaxed) as f64 / 1e6,
        mibz2::P_SORT_NS.load(Relaxed) as f64 / 1e6,
        mibz2::P_SEAL_NS.load(Relaxed) as f64 / 1e6,
        mibz2::P_NODES.load(Relaxed),
        mibz2::P_STEPS.load(Relaxed),
        mibz2::P_CONS.load(Relaxed),
        mibz2::P_DYNAMIC_SPLITS.load(Relaxed),
        mibz2::P_BANDS.load(Relaxed),
        mibz2::P_SHORT_CODES.load(Relaxed),
        mibz2::P_LONG_CODES.load(Relaxed),
        mibz2::P_TRACE_STEPS.load(Relaxed),
    );'''
    )
    (DIAG_DIR / "src" / "bin" / "probe_driver.rs").write_text(drv)

    # Instrument out_scratch_flat.rs at key landmarks
    osf_path = DIAG_DIR / "src" / "open" / "endpoint" / "out_scratch_flat.rs"
    osf = osf_path.read_text()

    # 1. Stock
    osf = osf.replace(
        "let tape = FlatSlice::create(scratch_out)?;",
        "let __t0 = std::time::Instant::now();\n        let tape = FlatSlice::create(scratch_out)?;",
        1,
    )
    osf = osf.replace(
        "let (mut remaining, mut steps) = (n, 0);\n        let spirals = widest > CERTIFIED_WIDTH;\n        stats.spirals = spirals;\n        if spirals {\n            e.eliminate::<true>(&mut remaining, &mut steps);\n        } else {\n            e.eliminate::<false>(&mut remaining, &mut steps);\n        }\n        stats.steps = steps;\n        if e.tape.failed {",
        """let __t1 = std::time::Instant::now();
        crate::P_SETUP_NS.fetch_add((__t1 - __t0).as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_NODES.fetch_add(e.nodes as u64 - 1, std::sync::atomic::Ordering::Relaxed);
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        crate::P_STEPS.fetch_add(steps as u64, std::sync::atomic::Ordering::Relaxed);
        let __t2 = std::time::Instant::now();
        crate::P_ELIM_NS.fetch_add((__t2 - __t1).as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        if e.tape.failed {""",
        1,
    )
    osf = osf.replace(
        "if collect_meta {\n            rle_meta.valid = true;\n        }\n\n        Some(cursors)",
        """let __t3 = std::time::Instant::now();
        crate::P_SEAL_NS.fetch_add((__t3 - __t2).as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_BANDS.fetch_add(bands.len() as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_SHORT_CODES.fetch_add((lens.len().saturating_sub(256)) as u64, std::sync::atomic::Ordering::Relaxed);
        if collect_meta {
            rle_meta.valid = true;
        }

        Some(cursors)""",
        1,
    )

    # 2. C5a
    osf = osf.replace(
        "let mut e = ConsElim::<L> {",
        "let __t0 = std::time::Instant::now();\n        let mut e = ConsElim::<L> {",
        1,
    )
    osf = osf.replace(
        "let num_cons = (e.top - e.base) / 2;\n        stats.rules = num_cons;\n        e.assign_bottom(stats.retained as u32);",
        """let num_cons = (e.top - e.base) / 2;
        let __t2 = std::time::Instant::now();
        crate::P_STEPS.fetch_add(steps as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_CONS.fetch_add(num_cons as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_NODES.fetch_add(e.nodes as u64 - 1, std::sync::atomic::Ordering::Relaxed);
        crate::P_ELIM_NS.fetch_add((__t2 - __t0).as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        stats.rules = num_cons;
        e.assign_bottom(stats.retained as u32);""",
        1,
    )
    osf = osf.replace(
        "        assert_eq!(id, 0);\n        if collect_meta {\n            rle_meta.valid = true;\n        }\n        cursors",
        """        assert_eq!(id, 0);
        let __t3 = std::time::Instant::now();
        crate::P_SEAL_NS.fetch_add((__t3 - __t2).as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_BANDS.fetch_add(bands.len() as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_SHORT_CODES.fetch_add((lens.len().saturating_sub(256)) as u64, std::sync::atomic::Ordering::Relaxed);
        if collect_meta {
            rle_meta.valid = true;
        }
        cursors""",
        1,
    )

    # 3. C5b
    osf = osf.replace(
        "let mut widest = 0u32;\n        let mut nodes = Vec::with_capacity(ns * 2 + 16);",
        "let __t0 = std::time::Instant::now();\n        let mut widest = 0u32;\n        let mut nodes = Vec::with_capacity(ns * 2 + 16);",
        1,
    )
    osf = osf.replace(
        "stats.steps = steps;\n        let num_cons = cons.len() / 2;\n        stats.rules = num_cons;\n\n        done.sort_unstable_by_key(|b| b.top);",
        """let __t2 = std::time::Instant::now();
        let num_cons = cons.len() / 2;
        crate::P_ELIM_NS.fetch_add((__t2 - __t0).as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_NODES.fetch_add(nodes.len() as u64 - 1, std::sync::atomic::Ordering::Relaxed);
        crate::P_DYNAMIC_SPLITS.fetch_add((nodes.len() - 1 - ns) as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_STEPS.fetch_add(steps as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_CONS.fetch_add(num_cons as u64, std::sync::atomic::Ordering::Relaxed);
        stats.steps = steps;
        stats.rules = num_cons;
        done.sort_unstable_by_key(|b| b.top);
        let __t2b = std::time::Instant::now();
        crate::P_SORT_NS.fetch_add((__t2b - __t2).as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);""",
        1,
    )
    osf = osf.replace(
        "        assert_eq!(bi, done.len());\n        if collect_meta {\n            rle_meta.valid = true;\n        }\n        cursors",
        """        assert_eq!(bi, done.len());
        let __t3 = std::time::Instant::now();
        crate::P_SEAL_NS.fetch_add((__t3 - __t2b).as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_BANDS.fetch_add(bands.len() as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_SHORT_CODES.fetch_add((lens.len().saturating_sub(256)) as u64, std::sync::atomic::Ordering::Relaxed);
        if collect_meta {
            rle_meta.valid = true;
        }
        cursors""",
        1,
    )

    # 4. N5
    osf = osf.replace(
        "let mut e = CoordElim::<L> {",
        "let __t0 = std::time::Instant::now();\n        let mut e = CoordElim::<L> {",
        1,
    )
    osf = osf.replace(
        "stats.steps = steps;\n        e.assign_bottom(stats.retained as u32);",
        """let __t2 = std::time::Instant::now();
        crate::P_ELIM_NS.fetch_add((__t2 - __t0).as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_NODES.fetch_add(e.nodes as u64 - 1, std::sync::atomic::Ordering::Relaxed);
        crate::P_STEPS.fetch_add(steps as u64, std::sync::atomic::Ordering::Relaxed);
        stats.steps = steps;
        e.assign_bottom(stats.retained as u32);""",
        1,
    )
    osf = osf.replace(
        "spelling.push(t.symbol as u8);\n                    cur = cur.wrapping_add(t.delta);",
        "spelling.push(t.symbol as u8);\n                    cur = cur.wrapping_add(t.delta);\n                    crate::P_TRACE_STEPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);",
        1,
    )
    osf = osf.replace(
        "        assert_eq!(id, 0);\n        if collect_meta {\n            rle_meta.valid = true;\n        }\n        cursors\n    }\n}",
        """        assert_eq!(id, 0);
        let __t3 = std::time::Instant::now();
        crate::P_SEAL_NS.fetch_add((__t3 - __t2).as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_BANDS.fetch_add(bands.len() as u64, std::sync::atomic::Ordering::Relaxed);
        crate::P_SHORT_CODES.fetch_add((lens.len().saturating_sub(256)) as u64, std::sync::atomic::Ordering::Relaxed);
        if collect_meta {
            rle_meta.valid = true;
        }
        cursors
    }
}""",
        1,
    )
    osf_path.write_text(osf)

    for arm_name, flags in [
        ("stock", []),
        ("c5a_cons", ["--cfg", "arm_c5a_cons"]),
        ("c5a_cons_dedup", ["--cfg", "arm_c5a_cons_dedup"]),
        ("c5b_implicit_gap", ["--cfg", "arm_c5b_implicit_gap"]),
        ("n5_coord_lazy", ["--cfg", "arm_n5_coord_lazy"]),
    ]:
        env = os.environ.copy()
        env["RUSTFLAGS"] = " ".join(flags + ["--cfg", "stage_timer"])
        subprocess.run(
            ["cargo", "build", "--release", "--bin", "probe_driver"],
            cwd=DIAG_DIR,
            env=env,
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        out = subprocess.check_output(
            [str(DIAG_DIR / "target/release/probe_driver"), "run", str(CORPUS), "seq", "1"],
            text=True,
        ).strip()
        print(f"{arm_name:<20} {out}")

if __name__ == "__main__":
    main()
