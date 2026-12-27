claim: decoder-composition--stream-source-pool
by: decoder-composition--stream-source-pool
outcome: partial
evidence: PR #3923; `research/composition-probes/stream-source-pool/shared/README.md`; the last run's readback, `frontier/deltas/2026-12-25-stream-placement-readback.md`

# The whole-block pool on shared cores only, registered for one i9 run

`bench-stream-shared-i9` tests a repaired build of #3923, by Louis's direction of 27 December. The last build passed every count on shared cores but failed the release-scaling contract on one 16 MB text file, a fixed cost of about 0.9 ms.

- **The repair.** The first 4 KiB decide whether text is given back, but 1 MiB was read first. Now only the 4 KiB are. Today's stream decoder also starts before the verdict. Stamped inside the process on a 4-CPU VM, that decoder gets its first input 0.09 ms later than without the pool, against 0.90 ms in the last build.
- **The cut.** One CPU a core keeps the stream decoder, by the last registration's outcome. Release scaling can gain at 12 to 20 threads only.
- **Asked again after a whole chunk.** Every parallel reader now asks a source once more when it gives nothing just after a full chunk.
- **The cells** time the contract's own text file on shared cores at 8 to 20 threads, which no run has done.

The rule, the outcomes and the predictions are frozen in the README. There is one run, whatever the result.

**A correction to the last readback** (`2026-12-25-stream-placement-readback.md`). It put the 0.9 ms down to the late start of the decoder's threads and ruled out the first read. The stamps show the opposite: early threads alone save 0.12 ms, the smaller read alone 0.58. The readback's VM timings were of whole decodes, and one command timed against itself there reads up to 0.6 ms apart. Its i9 figures and verdicts are unaffected.

**A finding about the contract.** Resampling the last run's residuals, its judge refuses about one build in five that has no loss at all, at 12 rounds and at 24, mostly at cells the change does not touch. Its rule reads 16 primary cells at 95%, and any Wikidata loss beyond noise fails. A failure of that kind goes to Louis with its figures; it is not rerun.

incidents: none
