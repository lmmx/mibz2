"""Audit-only join fingerprints, including every emitted word and exact handle."""

from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
for arm in sys.argv[1:]:
    dest = ROOT / "target/open-strict-phase-loop" / arm
    p = dest / "src/open/endpoint.rs"
    s = p.read_text()
    needle = "    fn join(&mut self, left: u32, right: u32) -> u32 {"
    assert s.count(needle) == 1
    s = s.replace(needle, "    fn join_inner(&mut self, left: u32, right: u32) -> u32 {")
    pos = s.index("    /// `word` repeated `q` times")
    wrapper = """    #[inline(always)]
    fn join(&mut self, left: u32, right: u32) -> u32 {
        let start = self.top;
        let result = self.join_inner(left, right);
        #[cfg(test)]
        {
            use std::sync::atomic::Ordering::Relaxed;
            let mut h = JOIN_FINGERPRINT.load(Relaxed);
            for value in [left, right, result, self.top as u32]
                .into_iter().chain(self.a[start..self.top].iter().copied()) {
                h = (h ^ u64::from(value)).wrapping_mul(0x100000001b3);
            }
            JOIN_FINGERPRINT.store(h, Relaxed);
        }
        #[cfg(not(test))]
        let _ = start;
        result
    }

"""
    s = s[:pos] + wrapper + s[pos:]
    s += """
#[cfg(test)]
pub(super) static JOIN_FINGERPRINT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0xcbf29ce484222325);
"""
    p.write_text(s)
    p = dest / "src/open/checks.rs"
    s = p.read_text()
    needle = "    assert_eq!(at, data.len());"
    assert s.count(needle) == 1
    s = s.replace(
        needle,
        needle
        + '\n    println!("join_rule_fingerprint {:016x}", super::endpoint::JOIN_FINGERPRINT.load(std::sync::atomic::Ordering::Relaxed));',
    )
    p.write_text(s)
