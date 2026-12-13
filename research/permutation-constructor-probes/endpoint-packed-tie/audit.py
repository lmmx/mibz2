#!/usr/bin/env python3
"""Add test-only join/rule fingerprints to both exact snapshot audit builds."""

from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
for arm in sys.argv[1:] or ("base", "candidate"):
    d = ROOT / "target/endpoint-packed-tie" / arm
    p = d / "src/open/endpoint.rs"
    s = p.read_text()
    s += """
#[cfg(test)]
pub(super) static JOIN_FINGERPRINT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0xcbf29ce484222325);
"""
    before = "            let word = self.join(self.word(x), self.word(y));"
    assert s.count(before) == 1
    s = s.replace(
        before,
        before
        + """
            #[cfg(test)]
            {
                use std::sync::atomic::Ordering::Relaxed;
                let mut h = JOIN_FINGERPRINT.load(Relaxed);
                for v in [x, y, aw, bw, self.word(x), self.word(y), word, self.top as u32]
                    .into_iter().chain(self.a[self.top - RULE..self.top].iter().copied()) {
                    h = (h ^ u64::from(v)).wrapping_mul(0x100000001b3);
                }
                JOIN_FINGERPRINT.store(h, Relaxed);
            }
""",
    )
    p.write_text(s)
    p = d / "src/open/checks.rs"
    s = p.read_text()
    needle = "    assert_eq!(at, data.len());"
    assert s.count(needle) == 1
    s = s.replace(
        needle,
        needle
        + """
    println!("join_rule_fingerprint {:016x}", super::endpoint::JOIN_FINGERPRINT.load(std::sync::atomic::Ordering::Relaxed));
""",
    )
    p.write_text(s)
