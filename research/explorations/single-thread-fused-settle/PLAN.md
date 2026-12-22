# Frozen plan: single-thread decode through the fused settle

Written before any timing. Research only: an overlay copy of `src/`, no production edit, no queue row.
The claim is [`single-thread-fused-settle`](../../../frontier/claims/single-thread-fused-settle.toml)
(owner direction, 19 December), still unbuilt. Base: `be447b48` (0.5.35).

**Problem.** `decode`, `decode_blocks` and the sequential `BzReader` invert a block, then read it
again for RLE1, then read the result again for its CRC. Every parallel worker does all three in one
pass (`invert_and_unrle_runs`).

**Change.** `decode_block_compact` calls that same pass into its scratch buffer and appends the
result. If the pass declines, the block takes today's path. No new `unsafe`.

**Prediction.** The i9 counters put the saving at about 12% of one-thread Wikidata decode. The new
path still pays one copy of the output, so I predict 0.88–0.93 on Wikidata and 0.99–1.01 on text,
whose blocks take the other inverse.

**Rule** (the claim's i9 thresholds, used here as a VM screen). One binary holds both paths and
switches at run time; 15 rounds, order alternating, one pinned core, default and JCC-32B builds.

- PROMISING: Wikidata paired median ≤ 0.94 in both builds, text ≤ 1.005 in both, all checks exact.
- STOP: Wikidata > 0.97 in either build, or any mismatch.
- Anything else: UNRESOLVED on this VM.

**Checks.** Output equal to libbzip2's on Wikidata and five generated corpora. On mutated
single-block files, the same bytes or the same error, block index and bit position as the shipped
path. The crate's own library tests with the new path on.
