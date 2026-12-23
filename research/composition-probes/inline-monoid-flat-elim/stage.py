#!/usr/bin/env python3
"""Stage the inline-monoid-flat-elim probe in a disposable tree under target/probe-monoid."""
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
STAGE = ROOT / "target" / "probe-monoid"


def stage(dest: Path = STAGE):
    dest.mkdir(parents=True, exist_ok=True)
    for sub in ("src", "examples"):
        p = dest / sub
        if p.exists():
            shutil.rmtree(p)
    shutil.copytree(ROOT / "src", dest / "src")
    shutil.copy2(ROOT / "Cargo.toml", dest / "Cargo.toml")
    shutil.copy2(ROOT / "Cargo.lock", dest / "Cargo.lock")
    (dest / "examples").mkdir()
    shutil.copy2(HERE / "driver.rs", dest / "examples" / "monoid_driver.rs")

    # Trim unrelated [[example]]/[[bench]]/[[test]] entries from Cargo.toml
    cargo_lines = (dest / "Cargo.toml").read_text().splitlines()
    out_lines = []
    skip = False
    for ln in cargo_lines:
        if ln.startswith(("[[example]]", "[[bench]]", "[[test]]")):
            skip = True
        elif ln.startswith("["):
            skip = False
        if not skip:
            out_lines.append(ln)
    out_lines.append(
        '\n[[example]]\nname = "monoid_driver"\npath = "examples/monoid_driver.rs"\n'
    )
    (dest / "Cargo.toml").write_text("\n".join(out_lines) + "\n")

    # Expose control hooks from src/lib.rs, src/open.rs, src/open/endpoint.rs
    lib_rs = dest / "src" / "lib.rs"
    lib_rs.write_text(lib_rs.read_text().replace("mod open;", "pub mod open;", 1))

    # Expose BzReader::fill_buf_or_err or just use BufRead in driver.rs
    open_rs = dest / "src" / "open.rs"
    open_txt = open_rs.read_text()
    open_txt += """
pub fn set_monoid_arm(arm: usize) { endpoint::set_monoid_arm(arm); }
pub fn set_monoid_meter(m: usize) { endpoint::set_monoid_meter(m); }
pub fn reset_monoid_timers() { endpoint::reset_monoid_timers(); }
pub fn snapshot_monoid_timers() -> [u64; 9] { endpoint::snapshot_monoid_timers() }
"""
    open_rs.write_text(open_txt)

    ep_rs = dest / "src" / "open" / "endpoint.rs"
    ep_txt = ep_rs.read_text()
    ep_txt += """
pub(super) fn set_monoid_arm(arm: usize) { out_scratch_flat::MONOID_ARM.store(arm, std::sync::atomic::Ordering::Relaxed); }
pub(super) fn set_monoid_meter(m: usize) { out_scratch_flat::MONOID_METER.store(m, std::sync::atomic::Ordering::Relaxed); }
pub(super) fn reset_monoid_timers() { out_scratch_flat::TIMERS.reset(); }
pub(super) fn snapshot_monoid_timers() -> [u64; 9] { out_scratch_flat::TIMERS.snapshot() }
"""
    ep_rs.write_text(ep_txt)

    # Wire induced_out_scratch_flat to induced_monoid_dispatch and append monoid_arms.rs
    osf_rs = dest / "src" / "open" / "endpoint" / "out_scratch_flat.rs"
    osf_txt = osf_rs.read_text()
    old_fn = """    pub(in crate::open) fn induced_out_scratch_flat(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        let most = Self::nodes_most(ns);
        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_with::<Wide>(ns, n, thin, stats, most, scratch_out)
        } else {
            self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)
        };
        match res {
            Some(cursors) => cursors,
            None => {
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        }
    }"""
    new_fn = """    pub(in crate::open) fn induced_out_scratch_flat(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [u8],
    ) -> [usize; 256] {
        self.induced_monoid_dispatch(ns, n, thin, stats, scratch_out)
    }"""
    assert old_fn in osf_txt, "induced_out_scratch_flat signature mismatch"
    osf_txt = osf_txt.replace(old_fn, new_fn, 1)
    arms_code = (HERE / "monoid_arms.rs").read_text()
    # Strip inner doc comments from arms_code before appending
    arms_clean = "\n".join(
        ln for ln in arms_code.splitlines() if not ln.startswith("//!")
    )
    osf_txt += "\n" + arms_clean + "\n"

    # Also allow `MIBZ2_MONOID_ARM` env var during `cargo test` by initializing on test entry if set
    osf_txt += r"""
#[cfg(test)]
mod monoid_unit_tests {
    use super::*;
    #[test]
    fn all_monoid_arms_match_stock_on_exhaustive_and_stress() {
        // Test every arm 1..=4 against arm 0 across binary <= 7, spirals, and wide inputs
        use crate::open::{Kernel, LIMIT};
        let mut records_cases: Vec<(Vec<u16>, usize, u32)> = Vec::new();
        // 1. All binary strings of length 1..=7 as run records
        for n in 1..=7usize {
            for mask in 0..(1u32 << n) {
                let mut recs = Vec::new();
                let mut i = 0;
                while i < n {
                    let b = ((mask >> i) & 1) as u8;
                    let mut w = 1u16;
                    while i + (w as usize) < n && (((mask >> (i + w as usize)) & 1) as u8) == b {
                        w += 1;
                    }
                    recs.push((u16::from(b) << 8) | w);
                    i += w as usize;
                }
                records_cases.push((recs, n, 0));
            }
        }
        // 2. Large synthetic spiral block (widest > CERTIFIED_WIDTH = 32768)
        {
            let mut recs = Vec::new();
            let mut rem = 40_000usize;
            while rem > 0 {
                let take = rem.min(127) as u16;
                recs.push((u16::from(b'a') << 8) | take);
                rem -= take as usize;
            }
            recs.push((u16::from(b'b') << 8) | 1);
            let mut rem2 = 40_000usize;
            while rem2 > 0 {
                let take = rem2.min(127) as u16;
                recs.push((u16::from(b'c') << 8) | take);
                rem2 -= take as usize;
            }
            recs.push((u16::from(b'd') << 8) | 1);
            let total: usize = recs.iter().map(|&r| (r & 0xFF) as usize).sum();
            records_cases.push((recs, total, 12345));
        }
        // 3. Long-word rich synthetic block (100 KiB structured JSON-like repeated runs)
        {
            let mut raw = Vec::new();
            for i in 0..2000u32 {
                raw.extend_from_slice(format!("{{\"id\":\"Q{}\",\"type\":\"item\",\"claims\":{{\"P31\":\"Q5\"}}}}\n", i % 97).as_bytes());
            }
            let n = raw.len();
            // Build BWT via simple suffix sort on first 16 KiB
            let slice = &raw[..16384];
            let m = slice.len();
            let mut idx: Vec<usize> = (0..m).collect();
            idx.sort_by(|&a, &b| {
                let mut k = 0;
                while k < m {
                    let ca = slice[(a + k) % m];
                    let cb = slice[(b + k) % m];
                    if ca != cb { return ca.cmp(&cb); }
                    k += 1;
                }
                std::cmp::Ordering::Equal
            });
            let p = idx.iter().position(|&x| x == 0).unwrap() as u32;
            let lcol: Vec<u8> = idx.iter().map(|&x| slice[(x + m - 1) % m]).collect();
            let mut recs = Vec::new();
            let mut i = 0;
            while i < m {
                let c = lcol[i];
                let mut w = 0usize;
                while i + w < m && lcol[i + w] == c { w += 1; }
                let mut left = w;
                while left > 0 {
                    let t = left.min(127) as u16;
                    recs.push((u16::from(c) << 8) | t);
                    left -= t as usize;
                }
                i += w;
            }
            records_cases.push((recs, m, p));
        }

        let mut k0 = Kernel::default();
        let mut kt = Kernel::default();
        let mut out0 = Vec::new();
        let mut outt = Vec::new();
        for (ci, (recs, n, p)) in records_cases.iter().enumerate() {
            MONOID_ARM.store(0, Ordering::Relaxed);
            out0.clear();
            k0.run::<true, true>(recs, *n, *p, LIMIT, &mut out0);
            for arm in 1..=12 {
                MONOID_ARM.store(arm, Ordering::Relaxed);
                outt.clear();
                kt.run::<true, true>(recs, *n, *p, LIMIT, &mut outt);
                assert_eq!(outt, out0, "arm {arm} mismatch on case {ci} (n={n}, p={p})");
            }
        }
        // Also test force_wide = true across arms 1..=12 on the last (16 KiB JSON BWT) case
        let (recs, n, p) = records_cases.last().unwrap();
        MONOID_ARM.store(0, Ordering::Relaxed);
        k0.endpoint.force_wide = true;
        out0.clear();
        k0.run::<true, true>(recs, *n, *p, LIMIT, &mut out0);
        kt.endpoint.force_wide = true;
        for arm in 1..=12 {
            MONOID_ARM.store(arm, Ordering::Relaxed);
            outt.clear();
            kt.run::<true, true>(recs, *n, *p, LIMIT, &mut outt);
            assert_eq!(outt, out0, "arm {arm} force_wide mismatch");
        }
        MONOID_ARM.store(0, Ordering::Relaxed);
    }
}
"""
    osf_rs.write_text(osf_txt)

    # Fix driver.rs to use std::io::BufRead (fill_buf) cleanly
    drv = dest / "examples" / "monoid_driver.rs"
    drv.write_text(
        drv.read_text()
        .replace("use std::io::Read;", "use std::io::{BufRead, Read};")
        .replace("r.fill_buf_or_err()", "r.fill_buf()")
    )
    print(f"Staged probe in {dest}")


if __name__ == "__main__":
    dest = Path(sys.argv[1]) if len(sys.argv) > 1 else STAGE
    stage(dest)
