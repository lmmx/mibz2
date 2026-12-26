claim: open-build-once
by: codex
outcome: partial
evidence: master 1ac3b8100e6567a20608ca68c8df80f3dc0d3c1b, #3935 1660596dd9142a2858cdec425bf8b9adf2cd647d, frontier/deltas/2026-12-23-open-admission-reconciliation.md, wait/open-build-once--settle-runs-gate-3935 at a41f7aff05

# Only the wider cap admits CI's runs block

**Decision.** Narrow the P1 question to the two actual arms and include the missing `src/open/out_tail_tour.rs` in the card. Keep the frozen tests. Admission waits at `idea` with 27 open claims against 25 allowed. The duplicate card is gone.

**Why the split matters.** CI on #3935 measured the three commits together at four threads, wall +3.0% [1.7, 4.3] and peak RSS +14%. The first two commits retain the 0.27 n cap.
For `ab gen` scale 4 the only runs block has 254,432 coded bytes, 46,692 run records, 126 thick strips and **73,202 retained rows**.
That fails 68,696 and clears 76,329. Only commit 925fb4e7c5 changes this admission. A paired comparison is still needed to attribute the wall and memory differences.

The block has 50,771 RLE1 frames. Even with a free dictionary summary, `Program::capture` cannot accept 10,000,235 bytes under its 508,864 byte ceiling.
Streamed `PageSettlement` also declines growth past 2 n. Moving that check before deferral avoids repeated searches.
A summary confined to successful captures therefore has zero headroom on this fixture. All 233 full Wikidata benchmark blocks already clear the old cap.

**Reproduction.** Generate `runs.bz2` via `ab gen corpora 4` at #3935, SHA-256 `af3be4d130faf312fe087baee037ca0d802dcf9cd6aefeefe9d9373b25a92fb8`.
Read its last column L through MTF decoding, or split maximal plain runs into 255-byte chunks and a remainder, RLE1 encode each, then sort cyclic rotations.
The marked row is 106,085 (width 1). L has 45,311 maximal runs and SHA-256 `173a275913e830116747f0385eabfe01261c53a2af4fe588c4e2c55de2dda35f`.
Count ceil(width / 127) records per run. The runs front admits it (1,079 run symbols in the 4,096 sample, 62,343 symbols including EOB). Apply `within_cap` at limit 16.

**Boundary check.** Split the encoded string at offsets whose rotation ranks are retained, starting at zero. Group equal words by content, optimistically ignoring separate codes for the same content.
Emit literals immediately, carry the trailing byte and run length 1 to 4, and, at 4, emit the next byte's value in copies of the carried byte and reset. Reject a final 4.
Replaying each (word, entry state) action in order recovered the exact bytes and block CRC `b7a3cae3` (MSB first, 04c11db7, initial and final XOR ffffffff).

- Of 269 spellings, 259 had multiple observed (output, exit state) pairs. 21,970 words start with a count, and ten more counts occur at offsets 1 through 3. A one-byte word 0x5c alone emitted 92 x, y or z bytes depending on the previous quartet.
- The 833 observed keys require 1,047 input bytes to build once and 102,259 bytes of unshared expanded payload. A hypothetical 16-byte descriptor adds 13,328 bytes and 1,171,232 logical descriptor bytes read across 73,202 visits, before indexing, tape and output traffic.
- A per-visit CRC chain also owes 73,202 polynomial updates at expanded lengths plus summary construction. The check here folds the final bytes. These are counts, without a timing or cache claim. The per-code CRC STOP (dead-ends row 121), R1 and R4 stand.

**What's next.** When admission has room, compare c797168f3e with 925fb4e7c5 on the exact CI input above. Preserve the separate CI gate and the frozen i9 decisions through `one-construction-i9-queue` and `open-build-once--decide-3935`.
The recipe uses a different runs file. No cap without the early decline.
**Handoff.** This consolidation requires independent exact-head `take-review` after release. A decision hold on an idea cannot verify its own integration.
**Incidents:** none
**Utility:** 2 | Identifies the exact cap crossing and the output limit a dictionary change cannot bypass.
**Retain obligations:** eecb8db61058 | Keep the two arms pending capacity, the independent runs check and i9 readback.
