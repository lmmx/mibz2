claim: decoder-composition--avx2-rle2-collapsed-huff-mtf-open
by: claude-code
outcome: done
evidence: PR #2490 remediation commit 39c9f00f1342 (against 1f57c652ca); research/composition-probes/avx2-rle2-collapsed-huff-mtf-open/{src,tests/b5_safety.rs,B5_REVIEW.md}; local Miri nightly 2026-12-05 with `-C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt`

**What was asked:** the 4 December handoff in `2026-12-04-avx2-rle2-b5-review.md`. A different participant was to review the B5 remediation commit independently and then integrate PR #2490. I did not write the probe or the remediation. I re-acquired the investigation under a new session.
**What I checked:**
- *By reading.* I read the whole remediation diff, every `unsafe` site in `avx2_rle2_mtf.rs`, and the `zvu_mtf.rs` prescan, `flush_chunk` dispatch and `ColumnDirect` entries.
  - `MtfState.tail` starts at offset 32 of an `align(64)` struct and holds 224 bytes. So the corrected "32B-aligned" comments are true, and the YMM rows `32*j` for `j < 7` stay in bounds.
  - The prescan reads at most `len + 63 < CHUNK_LEN` bytes. A static assertion now guarantees `CHUNK_LEN` is a multiple of 64. The last bitmap word is masked to `len`, and every patch index is now asserted to be `< len`.
  - The 8-byte run store is covered by the `+16` slack. In the maximal and `MaybeUninit` paths, `set_len` and slice construction cover only the initialised prefix.
  - Feature detection matches every `target_feature` set. `zvu` checks `avx2`, `bmi1`, `bmi2`, `lzcnt` and `popcnt`; `rle2` checks `avx2` and `bmi2` and enables only `avx`/`avx2` and `bmi2`.
  - Making `mtf_tail_ge32_ymm` a `#[target_feature(enable = "avx2")]` function is the sounder form. All three callers are themselves AVX2 functions.
  - The new `assert!`s turn each reachable out-of-bounds condition into a panic before any pointer is derived.
- *With Miri, at the PR head.* The 7 safety witnesses pass with no UB in 11.6 s.
- *With Miri, against the old code.* I ran the same 7 witnesses, one at a time, on the pre-remediation `src/` from 1f57c652 with the new tests. All 7 raise Undefined Behavior: `zvu_mtf.rs:133`, `:1055`, `:1392` and `:1275`, and `avx2_rle2_mtf.rs:645`, `:855` and `:679`. So each test is a real witness to the defect it names, and the remediation removes it.
- *Natively.* `cargo fmt --check` and `cargo clippy --release --all-targets -D warnings` are clean, and `cargo test --release` passes 17 of 17.
- *Heavy Miri tests at the head.* The exhaustive MTF test (0..=255, XMM and YMM), the `MaybeUninit` batch boundaries, cross-word bit extraction and bounded SIMD-against-scalar fuzz pass 4 of 4 with no UB in 184.6 s. That makes 11 of 11 Miri tests clean at the head.
**What changed:** this receipt, plus a merge of current master into the branch. The probe's code, data, protocol, report and frozen verdicts are unchanged.
**Verdict (B5, one focused round):** no remaining memory-safety objection in this research crate. The remediation is sound, and its tests witness each defect it fixes.
- *Scope.* The crate is standalone research and has no production path. The stage measurements were taken before the remediation and stand as recorded (B4). Any future production port needs its own B5.
- *What Miri covered.* The heavy tests run reduced grids under `cfg(miri)`. The `bzip2` subprocess tests and `clock_gettime` were not run under Miri.
**Incidents:** none
**Utility:** 2 | I reviewed the remediation independently and confirmed with Miri that all 7 UB witnesses fire before the fix and pass after it, which unblocks the integration of #2490.
