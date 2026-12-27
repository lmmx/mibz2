claim: decoder-composition--stream-source-pool
by: decoder-composition--stream-source-pool
outcome: partial
evidence: PR #3923; `research/composition-probes/stream-source-pool/shared/README.md`; the last run's readback, `frontier/deltas/2026-12-25-stream-placement-readback.md`

# The whole-block pool on shared cores only, registered for one i9 run

`bench-stream-shared-i9` tests a repaired build of #3923, by Louis's direction of 27 December. The last build passed every count on shared cores but failed the release-scaling contract on one 16 MB text file, a fixed cost of about 0.9 ms.

- **The repair.** Today's stream decoder is started before the first header decides, not after. On a 4-CPU VM, 1,200 paired rounds, one text file is level with today's reader: +0.05 ms [-0.28, +0.39], against +0.68 [+0.37, +1.01] for the last build.
- **The cut.** One CPU a core keeps the stream decoder, by the last registration's outcome. Release scaling can gain at 12 to 20 threads only.
- **Asked again after a whole chunk.** Every parallel reader now asks a source once more when it gives nothing just after a full chunk.
- **The cells** time the contract's own text file on shared cores at 8 to 20 threads, which no run has done.

The rule, the outcomes and the predictions are frozen in the README. There is one run, whatever the result.

**A finding about the contract.** Resampling the last run's residuals, its judge refuses about one build in five that has no loss at all, at 12 rounds and at 24, mostly at cells the change does not touch. Its rule reads 16 primary cells at 95%, and any Wikidata loss beyond noise fails. A failure of that kind goes to Louis with its figures; it is not rerun.

incidents: none
