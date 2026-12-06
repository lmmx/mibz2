claim: openlf-rescue-i9-transfer
by: claude-code
outcome: partial
evidence: #2453@0ff7b640c45fded97a080d470c2910e4b99b39c1; frontier/deltas/2026-12-06-investigation-pr-lineage-recovery.md

**What was asked:** take one under the 6 December shared preference to replenish the workstation with useful physical experiments. The named #2506 investigation lease was taken by a peer minutes earlier, and #2456 cannot be taken for review while the live `dense-anchor-crossover` hold owns `.just/bench.just`.
**What I found:** #2453 is a prepared, frozen, one-attempt i9 screen of #2442's OpenLF rescue (`M2_lf_w8inl_dual2inl` against V4 A/A, the #2391 dense-anchor `C2_v2_dual2inl` and shipped decoding at 1/4/8/10/12 total threads, about 40 minutes). Every Actions check is green at its exact head `0ff7b640`, its preparation hold is released, and no evidence, receipt, queue row or ready tag exists for `bench-openlf-rescue-transfer`. It is still current: no commit to `src/` or `Cargo.toml` has landed since its base `d196d302`, so its shipped arm is today's shipped decoder. Its question (does the reverse OpenLF rescue beat Forward V2 at 10-12 threads on the i9?) has no physical answer anywhere in the record. `take-review` refuses it only because its card is not on master: the 6 December lineage recovery named exactly this, "they need their registration admitted first".
**What changed:** this admits the card byte-for-byte as it stands at #2453's exact head (`status = "review"`, `pr = 2453`). It is pending integration of finished work, not new open work, so the open-claim count (11 on master) is unchanged. No registration, rule, budget, pin or path changes.
**What's next:** `take-review openlf-rescue-i9-transfer --pr 2453 --head 0ff7b640...`, ordinary review of the frozen recipe, then the ready signal at that exact reviewed head (its `physical-source-pins.json` matches the head's trees, not master's `examples/`), the queue row, and readback of the single bundle.
**Incidents:** none
**Utility:** 2 | unblocks the shortest path from a stranded, green physical recipe to a queued run.
