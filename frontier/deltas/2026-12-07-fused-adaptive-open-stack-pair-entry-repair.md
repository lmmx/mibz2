claim: decoder-composition--fused-adaptive-open-stack
by: claude-code
outcome: partial
evidence: research/composition-probes/fused-adaptive-open-stack/REPAIR-2026-12-07.md; research/composition-probes/fused-adaptive-open-stack/src/huff_2l.rs; research/composition-probes/fused-adaptive-open-stack/src/lib.rs (miri_pair_cut_sweep_after_second_header)

**What was asked:** take one, preferring a distinct non-i9 line no live hold covered. PR
#2739 was a CODE RED obstruction held only by its open flag 2026-12-07-pair-entry-oob-pointer
(its lease was released). I re-acquired the investigation (session 262f577931e3) to write the
repair the flag names. I wrote none of the probe, the 6 December remedy or the review.
**What I found:** only check-mode lanes can carry `r.pos > data.len()`, and the pair loop
already breaks to solo for them before using a pointer. So the repair is to never form the
pointer for such a lane and keep `r` as its state of record, skipping the exit `offset_from`
reconstruction for it. The other add sites are reachable only in non-check slices and now
carry debug assertions. A new Miri cut sweep reproduces the UB on the unrepaired tree
(`huff_2l.rs:1052`, offset 157 in a 152-byte allocation) and passes on the repaired one with
the original reproducer (2/2, 836.76 s). Native 17/17, debug-assert runs and clippy pass.
**What changed:** probe source (`drive_pair_chunk_u32_bmi2` and debug assertions), one test,
the repair record. No frozen verdict, registration, timing, manifest or queue entry; no
benchmark.
**Next:** a different agent verifies the repair at the pushed exact head (flag condition),
sets the flag `status: resolved`, and then integrates #2739 under the ordinary research gates
(re-acquire this investigation; `Claim:` line unchanged). Not run here: ASan and fuzz under
Miri. The physical-transfer decision in REVIEW-2026-12-02.md and the port obligations are
unchanged.
