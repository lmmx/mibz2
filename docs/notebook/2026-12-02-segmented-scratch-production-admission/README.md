# Segmented scratch arena: production admission of the decoupled flush (§2a route)

Claim `segmented-scratch-rss-trim-rescue` (held by claude-code, session `a5cf86efaed2`). Append-only.

## What is being admitted, and under which rule

The candidate is the decoupled-flush tree already built and recorded in
[`2026-12-02-segmented-scratch-decoupled-flush`](../2026-12-02-segmented-scratch-decoupled-flush/README.md):
#1819's Segmented scratch arena (`0e422376`'s source diff) plus `room_segments` running full
`TILE = 256` passes with a flush that splits across at most one chunk boundary, `SEG_CHUNK = 512`
(that record's variant 2; branch `build/segmented-scratch-decoupled-flush` commit `08c1c9d3`),
cherry-picked unchanged onto master `6283e893` (no `src/` commit on master since its base).

Two earlier verdicts stand and are not re-scored or re-run here:
- #1819's C6 i9 registration: STOP (`origin/evidence` `485aec45`), 36/37 gates, only `pattern/1`
  wall `1.1225 [1.0841, 1.1623]`.
- The decoupled-flush investigation's own VM rule: STOP at its clause-1 *instruction* bar
  (`pattern/1` callgrind Ir `1.0488` > `1.03`), while its wall clause passed
  (`pattern/1` `0.940 [0.853, 1.035]`) and every run was byte-exact.

This record asks a different question, the production one: does the candidate meet
PERFORMANCE-POLICY §2 "A memory gain is a gain", read with §2a's initial application to this
mechanism (owner authority to admit it separately, with #1819's measured `pattern/1` loss,
+12.25% wall, as the bound of a specific exception, not a general allowance)? The decoupled flush
removes about 80% of #1819's extra `pattern` instructions, so it is the cheaper, more valuable
form of the mechanism that §2a says to retain.

## Frozen before data (2 December 2026, 17:15Z)

**Gate 1, safety and exactness (exact head).** `cargo fmt --check`; `cargo clippy --all-targets
-- -D warnings` under default, `trace`, `forward-anchor-lanes`, `walk-stats`; full
`cargo test --release` (default and `forward-anchor-lanes`); Miri 0 UB on the bwt/coop `miri_*`
tests and `open::b5::miri_open_kernel_small_columns` where a nightly toolchain can be installed
(recorded as not run otherwise); net `unsafe` occurrences `<= 0` against master; byte-exact
output on every timed run. Any failure: no PR is proposed for merge.

**Gate 2, admission evidence (paired, executing the code).** Local paired native run on this
4-vCPU VM, `ab run --arms mibz2,mibz2@<master ab>` (candidate in-process, master
`6283e893`'s `ab` as the other arm), `ab gen` corpora at default scale, threads 1 and 4,
12 rounds, followed by CI's paired bench on the PR's exact head. Decision, per §2:
1. primary memory gain: `text` peak RSS 95% interval wholly below `0.90` of base at 1T and/or 4T;
2. no primary loss: no `text` wall interval wholly above 1 at any thread count (VM run and CI);
3. secondary: point estimates `<= 1.05`, except `pattern/1`, bounded by §2a at `<= 1.1225`.
   Anything beyond these is reported and the PR is not merged without the owner.
`wikidata` is not in `ab gen`; CI's bench is the primary-corpus evidence for it. A primary loss
flagged by CI gets one re-run (§2 "one bench run decides").

**Budget.** One local run (~40 min of VM time), one CI cycle plus at most one primary re-run.
No variant search: the candidate is fixed above.
