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

## Addendum 1: the rule returned STOP; what the time really is (exploratory)

The fused path is a null: Wikidata 1.0083 default, 0.9958 JCC-32B (`results/time.txt`). It runs on all
233 Open blocks, but the shipped finish takes 102 ms and appending finished bytes alone takes 90 ms
(`results/diagnosis.txt`). So most of the stage priced as RLE1 and CRC is writing fresh output memory.

Written before timing the next table. One thread, shipped decode path, only the output's memory
changed: `fresh` (shipped); `populate` (each block's pages requested in one `MADV_POPULATE_WRITE`);
`huge` (`MADV_HUGEPAGE` on the output); `reuse` (glibc told to keep freed memory, so a repeat decode
gets pages it already owns; needs no code change). If provisioning is the cost, `reuse` should remove
well over half of the 90 ms. This ranks causes and admits nothing.

## Addendum 2: do the two changes combine? (exploratory, written before timing)

`results/provisioning.txt`: `reuse` removes half of the finish (87 to 42 ms), a little short of the
"well over half" predicted. `populate` takes about 5% off the decode; `huge` adds about 22%.

Next, a factorial: {shipped, fused} × {fresh, populate, reuse}, one process an arm, arm order rotated
over 5 repeats, both builds, Wikidata and text. Prediction: fused gains at least 3% under `reuse`,
where page faults no longer hide it, and less under `populate`. A VM result can only nominate.

## Addendum 3: the sequential reader, which already recycles its buffer

Written before timing. `BzReader` on one thread takes the same `decode_block_compact`, but into a
buffer it reuses, so page faults should not hide the fused pass. The first plan's binary (no
instrumentation), 15 alternating rounds, output drained through `read` into one 64 KiB buffer.
Prediction 0.94–0.97 on Wikidata. PROMISING at ≤ 0.97 in both builds with text ≤ 1.005 in both, and
identical output; otherwise not nominated.

## Addendum 4: swap instead of copy

Addendum 3 missed: the reader is a null (`results/reader.txt`). The fused arm still copies every block
from scratch to the reader's empty buffer. Written before timing: where the output is empty, swap the
two buffers. Same binary design, rounds and thresholds as Addendum 3. Prediction 0.93–0.97 on
Wikidata. This is the last variant tried here.
