claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: #3253 merged c9b39dd8 (OSF default-on, ADOPT #3269); #3271 merged a69b94ad (base resolves py-0.5.24 a62c6de6); release/0-5-25-candidate-osf at a69b94ad; bench/recalibrate-0525-osf 4aa3fb9f

**Combined 0.5.25 candidate pinned at master `a69b94ad`** (owner scope: packaging repair plus OSF on adoption; measured against 0.5.24).
- **Against the packaging-only pin `628eb52d`:** the decoder inputs differ only by OSF's default flip (`Cargo.toml`) and one gated white-box statistic (`src/open/endpoint.rs`). The `exclude` list and the 197-file, 1.8 MiB crate are unchanged; I re-checked them at #3253's head.
- **Base:** `py-0.5.24` (`a62c6de6`), which `release_preflight.py` resolves at the pin after #3271. The 0.5.23 → 0.5.24 leg is already evidenced: 0.5.24's decoder is `fad4dc5a`, which passed against v0.5.23 on 7 December, as did `628eb52d` today. No comparison is duplicated.
- **§3.1:** Test, Miri and Fingerprint dispatched on `release/0-5-25-candidate-osf` at the pin. Test was also dispatched on the recipe branch.
- **§3.2:** Benchmark dispatched on the candidate branch with `base=a62c6de6`.
- **§3.3:** unchanged from `2026-12-13-release-0-5-25-candidate.md`, except that `out-scratch-flat` is now shipped (default). Its comment says so, and `--no-default-features` builds stock.
- **§5c:** `bench-recalibrate-0525-osf` uses the 0525 design unchanged, re-pinned to `a69b94ad`. Its registration was frozen before the data, and its prediction is that every reference stays.
- **§3.5:** `bench-release-preflight` at `a69b94ad` against `py-0.5.24`.

**Queue:** the read `bench-recalibrate-0525` row is removed (read back in #3268). The new recalibration row is added, and the preflight row moves to the combined pin. Ready tags are set once Test is green at both pins.

**Superseded, kept as evidence:** the `628eb52d` pin and its ready tags, its recalibration (#3268) and its §3.5 VALID PASS against v0.5.23 (#3270).
