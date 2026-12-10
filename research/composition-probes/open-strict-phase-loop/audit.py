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
    if arm != "base":
        s = s.replace(
            "        self.set_width(winner, remainder);",
            """        #[cfg(test)]
        {
            use std::sync::atomic::Ordering::Relaxed;
            PHASE_COUNTS[0].fetch_add(1, Relaxed);
            PHASE_COUNTS[1].fetch_add(cuts as u64, Relaxed);
            PHASE_COUNTS[2].fetch_max(cuts as u64, Relaxed);
            let exit = if next == winner { 3 } else if self.width(next) == remainder { 4 } else { 5 };
            PHASE_COUNTS[exit].fetch_add(1, Relaxed);
        }
        self.set_width(winner, remainder);""",
        )
    s += """
#[cfg(test)]
pub(super) static PHASE_COUNTS: [std::sync::atomic::AtomicU64; 6] = [const {std::sync::atomic::AtomicU64::new(0)}; 6];
"""
    if arm == "hoisted":
        s = s.replace("        // AUDIT_FIXED_ENTRY", "        let start = self.top;")
        s = s.replace(
            "        // AUDIT_FIXED_EXIT",
            """        #[cfg(test)]
        {
            use std::sync::atomic::Ordering::Relaxed;
            let (left, right) = if SIDE == 1 { (fixed, variable) } else { (variable, fixed) };
            let mut h = JOIN_FINGERPRINT.load(Relaxed);
            for value in [left, right, result, self.top as u32]
                .into_iter().chain(self.a[start..self.top].iter().copied()) {
                h = (h ^ u64::from(value)).wrapping_mul(0x100000001b3);
            }
            JOIN_FINGERPRINT.store(h, Relaxed);
        }
        #[cfg(not(test))]
        let _ = start;""",
        )
        s += (HERE / "fixed-tests.inc").read_text()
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
    s += """
"""
    s = s.replace(
        '    println!("join_rule_fingerprint',
        '    println!("strict_phase_counts {:?}", super::endpoint::PHASE_COUNTS.each_ref().map(|n| n.load(std::sync::atomic::Ordering::Relaxed)));\n    println!("join_rule_fingerprint',
    )
    p.write_text(s)
