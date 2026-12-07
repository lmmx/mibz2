claim: decoder-composition--rle1-inplace-shift
by: claude-code
outcome: done
evidence: research/composition-probes/rle1-inplace-shift/INVESTIGATION.md; research/composition-probes/rle1-inplace-shift/data/bench2_run.tsv; research/composition-probes/rle1-inplace-shift/data/census_wikidata.tsv; src/rle.rs@a27014bc; wikidata.bz2 sha256 82f65ace

**What was asked:** whether `unrle_in_place`'s up-shift (moving `buf[first..n]` up by the largest prefix growth before compacting) is a measurable extra pass, and whether an exact schedule that moves fewer bytes, or none, pays.
**What I found:**
- *Census:* 59 of 431 wikidata blocks have `shift > 0` (largest 193 B); the up-shift moves an extra 0.238 n, and a split schedule could cut that to 0.051 n. Text has 16 of 23 such blocks. But the forward compaction already moves almost the whole block whenever any run is not neutral (median 7 runs a block).
- *Timing (4-vCPU VM, runs found outside the clock, 21 paired repeats):* against shipped, out-of-place on `shift > 0` is 1.061x on wikidata (0/21 wins) and 1.104x on text; the best-of split schedule is 1.044x; a late up-shift ties at 0.994x. Moving bytes within the buffer the walk has just written is cheaper than writing them to the colder spare buffer. Frozen bar (<= 0.97) not met; scoped STOP row added to `frontier/dead-ends.tsv`.
- *Prize bound:* all byte moves of in-place RLE1 are about 2.75 ms of a 505 ms single-thread wikidata decode (0.54%), so deferring the expansion to the delivery copy, with the CRC kept on the worker, is not worth a delivery-path change. On text, CRC over many short stretches makes it slower.
**What changed:** the standalone probe `research/composition-probes/rle1-inplace-shift/` (safe Rust, every arm byte- and CRC-exact on 464 real blocks and 20,000 synthetic run structures, unfinished-run refusal kept), its investigation log, findings and raw TSVs; one dead-ends row. No `src/` change.
**What's next:** nothing on this route. RLE1's remaining cost is mostly CRC, already under `word-crc-affine` and `rle1-crc-transfer-summary`.
**Caveats:** VM evidence, not i9; the instrument is noisy (an identical-path arm read 1.057x on the tiny `random` corpus), but the wikidata direction holds in nearly every repeat. Guard corpora were generated locally (recipe and SHA-256 in the log), not the pinned panel. Separately recorded incident `2026-12-02T165736Z-390c3f.md`: `brief`'s CODE RED counts programme-investigation PRs as missing claims.
**Incidents:** 2026-12-02T165736Z-390c3f.md
**Utility:** 2 | Closes a small worker-side lever with exact measurements, so no one ports an out-of-place RLE1 or a deferred delivery expansion expecting a gain.
**Enjoyment:** 3. **Strain:** 2.
