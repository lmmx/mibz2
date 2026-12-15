"""Stage-level timing and RLE1 AVX2/scalar dissection for `affix-flat-direct-chunk-nostitch`.

Builds non-LTO instrumented binaries in `target/affix-nostitch/diag/` (untouched timed binaries).
"""

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DIAG_BASE = ROOT / "target" / "affix-nostitch" / "diag"
BZ2 = ROOT / "target" / "affix-nostitch" / "wikidata.bz2"

sys.path.insert(0, str(HERE))
import build  # type: ignore

DIAG_MOD = r"""
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
pub static INDUCE_NS: AtomicU64 = AtomicU64::new(0);
pub static WIRE_NS: AtomicU64 = AtomicU64::new(0);
pub static WALK_NS: AtomicU64 = AtomicU64::new(0);
pub static RLE_NS: AtomicU64 = AtomicU64::new(0);
pub static AVX2_BYTES: AtomicU64 = AtomicU64::new(0);
pub static SCALAR_BYTES: AtomicU64 = AtomicU64::new(0);
pub static AVX2_CALLS: AtomicU64 = AtomicU64::new(0);
pub static SCALAR_CALLS: AtomicU64 = AtomicU64::new(0);
pub static SHORT_SPAN_BYTES: AtomicU64 = AtomicU64::new(0);

#[inline(always)]
pub fn cpu_ns() -> u64 {
    let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") else { return 0 };
    s.split_whitespace().next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0)
}

pub fn reset() {
    for v in [&INDUCE_NS, &WIRE_NS, &WALK_NS, &RLE_NS, &AVX2_BYTES, &SCALAR_BYTES, &AVX2_CALLS, &SCALAR_CALLS, &SHORT_SPAN_BYTES] {
        v.store(0, Relaxed);
    }
}
pub fn snapshot() -> [u64; 9] {
    [
        INDUCE_NS.load(Relaxed),
        WIRE_NS.load(Relaxed),
        WALK_NS.load(Relaxed),
        RLE_NS.load(Relaxed),
        AVX2_BYTES.load(Relaxed),
        SCALAR_BYTES.load(Relaxed),
        AVX2_CALLS.load(Relaxed),
        SCALAR_CALLS.load(Relaxed),
        SHORT_SPAN_BYTES.load(Relaxed),
    ]
}
"""

DIAG_DRIVER = r"""
#![forbid(unsafe_code)]
use mibz2::{bwt::OpenCells, decode_block, stream::{Event, Scanner, SliceSource}, Kernels, Scratch};
use std::fs;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bz2 = fs::read(&args[1]).expect("read bz2");
    let copies: usize = args[2].parse().unwrap();
    let mut multi = Vec::with_capacity(bz2.len() * copies);
    for _ in 0..copies {
        multi.extend_from_slice(&bz2);
    }
    let k = Kernels::detect();
    for pass in 0..2 {
        mibz2::stage_diag::reset();
        let c0 = mibz2::stage_diag::cpu_ns();
        let mut scan = Scanner::new(SliceSource(&multi));
        let mut worker = Scratch::<OpenCells>::default();
        let mut syms = Vec::new();
        let mut out = Vec::new();
        let mut scan_ns = 0u64;
        let mut dec_ns = 0u64;
        let mut bytes = 0usize;
        loop {
            let ts = mibz2::stage_diag::cpu_ns();
            let ev = scan.next(syms).unwrap();
            scan_ns += mibz2::stage_diag::cpu_ns().saturating_sub(ts);
            let Event::Block { symbols, .. } = ev else { break };
            out.clear();
            let td = mibz2::stage_diag::cpu_ns();
            decode_block(&symbols, k, &mut worker, &mut out).unwrap();
            dec_ns += mibz2::stage_diag::cpu_ns().saturating_sub(td);
            bytes += out.len();
            syms = symbols.syms;
        }
        let cpu_ms = mibz2::stage_diag::cpu_ns().saturating_sub(c0) as f64 / 1e6;
        if pass == 1 {
            let s = mibz2::stage_diag::snapshot();
            println!(
                "DIAG bytes={} cpu_ms={:.1} scan_ms={:.1} dec_ms={:.1} induce_ms={:.1} wire_ms={:.1} walk_ms={:.1} rle_ms={:.1} avx2_mb={:.2} scalar_mb={:.2} short_mb={:.2} avx2_calls={} scalar_calls={}",
                bytes,
                cpu_ms,
                scan_ns as f64 / 1e6,
                dec_ns as f64 / 1e6,
                s[0] as f64 / 1e6,
                s[1] as f64 / 1e6,
                s[2] as f64 / 1e6,
                s[3] as f64 / 1e6,
                s[4] as f64 / 1e6,
                s[5] as f64 / 1e6,
                s[8] as f64 / 1e6,
                s[6],
                s[7],
            );
        }
    }
}
"""


def build_diag(name: str) -> Path:
    """Build a non-LTO stage-timed diagnostic binary for an arm."""
    spec = build.ARMS[name]
    arm_dir = DIAG_BASE / name
    if arm_dir.exists():
        shutil.rmtree(arm_dir)
    arm_dir.mkdir(parents=True)
    src = arm_dir / "src"
    shutil.copytree(ROOT / "src", src)
    if spec is not None:
        build.patch_affix_and_ds(src, spec)

    (src / "stage_diag.rs").write_text(DIAG_MOD, encoding="utf-8")
    lib_rs = src / "lib.rs"
    lib_rs.write_text(
        lib_rs.read_text(encoding="utf-8") + "\npub mod stage_diag;\n",
        encoding="utf-8",
    )

    open_rs = src / "open.rs"
    # Time Induce
    if spec is not None and spec[0] == "affix":
        build.swap(
            open_rs,
            "        self.affix_active = false;\n        let mut cursors = if INDUCE {",
            "        let _t_ind = crate::stage_diag::cpu_ns();\n        self.affix_active = false;\n        let mut cursors = if INDUCE {",
        )
    else:
        build.swap(
            open_rs,
            "        let mut cursors = if INDUCE {",
            "        let _t_ind = crate::stage_diag::cpu_ns();\n        let mut cursors = if INDUCE {",
        )
    build.swap(
        open_rs,
        "        stats.bands = self.bands.len();",
        "        crate::stage_diag::INDUCE_NS.fetch_add(crate::stage_diag::cpu_ns().saturating_sub(_t_ind), std::sync::atomic::Ordering::Relaxed);\n        stats.bands = self.bands.len();",
    )

    # Time Wire
    build.swap(
        open_rs,
        "        let xor = !lanes::fits(wide, self.lens.len(), m, bits);",
        "        let _t_wire = crate::stage_diag::cpu_ns();\n        let xor = !lanes::fits(wide, self.lens.len(), m, bits);",
    )
    build.swap(
        open_rs,
        "        (stats, mark, bits)\n    }",
        "        crate::stage_diag::WIRE_NS.fetch_add(crate::stage_diag::cpu_ns().saturating_sub(_t_wire), std::sync::atomic::Ordering::Relaxed);\n        (stats, mark, bits)\n    }",
    )

    # Time Walk and RLE
    if spec is not None and spec[2] != "none":
        build.swap(
            open_rs,
            "        if can_ds {\n            let ok = ",
            "        if can_ds {\n            let _t_wk = crate::stage_diag::cpu_ns();\n            let ok = ",
        )
        build.swap(
            open_rs,
            "            if ok {\n                if outq_in_out {\n                    out.clear();\n                }\n                return Some(self.open.spans.unrle_append_with_crc(stage, out, n, k));\n            }",
            "            crate::stage_diag::WALK_NS.fetch_add(crate::stage_diag::cpu_ns().saturating_sub(_t_wk), std::sync::atomic::Ordering::Relaxed);\n            if ok {\n                if outq_in_out {\n                    out.clear();\n                }\n                let _t_rle = crate::stage_diag::cpu_ns();\n                let r = self.open.spans.unrle_append_with_crc(stage, out, n, k);\n                crate::stage_diag::RLE_NS.fetch_add(crate::stage_diag::cpu_ns().saturating_sub(_t_rle), std::sync::atomic::Ordering::Relaxed);\n                return Some(r);\n            }",
        )
        ds_rs = src / "open" / "direct_slice.rs"
        build.swap(
            ds_rs,
            """                        if out.capacity() - out.len() >= cut + 64 {
                            crate::rle::unrle(&rem[..cut], out, k)?;
                        } else {
                            crate::rle::unrle_scalar(&rem[..cut], out, 0)?;
                        }""",
            """                        if out.capacity() - out.len() >= cut + 64 {
                            crate::stage_diag::AVX2_BYTES.fetch_add(cut as u64, Relaxed);
                            crate::stage_diag::AVX2_CALLS.fetch_add(1, Relaxed);
                            crate::rle::unrle(&rem[..cut], out, k)?;
                        } else {
                            crate::stage_diag::SCALAR_BYTES.fetch_add(cut as u64, Relaxed);
                            crate::stage_diag::SCALAR_CALLS.fetch_add(1, Relaxed);
                            crate::rle::unrle_scalar(&rem[..cut], out, 0)?;
                        }""",
        )
        build.swap(
            ds_rs,
            "                // Short span or trailing long identical-byte run: exact scalar drain + carry.\n                let ti = drain_scalar(rem, rem.len(), out);",
            "                // Short span or trailing long identical-byte run: exact scalar drain + carry.\n                crate::stage_diag::SHORT_SPAN_BYTES.fetch_add(rem.len() as u64, Relaxed);\n                let ti = drain_scalar(rem, rem.len(), out);",
        )
    else:
        build.swap(
            open_rs,
            "    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {\n        let use_lanes =",
            "    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {\n        let _t_wk = crate::stage_diag::cpu_ns();\n        let use_lanes =",
        )
        build.swap(
            open_rs,
            """        #[cfg(feature = "ideal-construction")]
        crate::ideal::construction::record_walk(
            use_lanes,
            t_walk.elapsed().as_nanos().min(u64::MAX as u128) as u64,
        );
    }""",
            """        crate::stage_diag::WALK_NS.fetch_add(crate::stage_diag::cpu_ns().saturating_sub(_t_wk), std::sync::atomic::Ordering::Relaxed);
        #[cfg(feature = "ideal-construction")]
        crate::ideal::construction::record_walk(
            use_lanes,
            t_walk.elapsed().as_nanos().min(u64::MAX as u128) as u64,
        );
    }""",
        )
        build.swap(
            lib_rs,
            "            return finish(&s.ll, b.crc, k, out);",
            "            let _t_rle = crate::stage_diag::cpu_ns();\n            let _res = finish(&s.ll, b.crc, k, out);\n            crate::stage_diag::RLE_NS.fetch_add(crate::stage_diag::cpu_ns().saturating_sub(_t_rle), std::sync::atomic::Ordering::Relaxed);\n            return _res;",
        )

    rlib = arm_dir / "libmibz2.rlib"
    subprocess.run(
        [
            "rustc",
            "--crate-name=mibz2",
            "--crate-type=rlib",
            "--edition=2021",
            "-Copt-level=3",
            "--cfg",
            'feature="pooled-division"',
            str(src / "lib.rs"),
            "-o",
            str(rlib),
        ],
        check=True,
    )
    drv_rs = arm_dir / "diag_driver.rs"
    drv_rs.write_text(DIAG_DRIVER, encoding="utf-8")
    exe = arm_dir / f"diag_{name}"
    subprocess.run(
        [
            "rustc",
            "--edition=2021",
            "-Copt-level=3",
            str(drv_rs),
            "--extern",
            f"mibz2={rlib}",
            "-o",
            str(exe),
        ],
        check=True,
    )
    return exe


def main():
    """Build and execute stage dissection across requested arms."""
    arms = sys.argv[1:] or ["stock", "af", "af_sd", "ds", "af_ds"]
    for name in arms:
        print(f"=== Building & running diag: {name} ===", flush=True)
        exe = build_diag(name)
        out = subprocess.check_output([str(exe), str(BZ2), "4"], text=True)
        print(f"[{name}] {out.strip()}", flush=True)


if __name__ == "__main__":
    main()
