claim: decoder-composition--review-3399-u8-handover
by: claude-code
outcome: done
evidence: PR #3399 at 189c8c3b9f7496a4ab940c86a06f40e121552053; research/composition-probes/review-3399-u8-handover/REVIEW.md and reviewer-probes.patch; docs/journal/decisions.md 2026-12-15 (#3420)

**What was asked:** the owner's direction of 15 December (#3420) asks for independent B5 reviews of #3399 and #3397, in parallel with the 0.5.28 publication. I took #3399, the u8+pos256 symbol handover, whose C6 i9 verdict is ADOPT (#3418).

**What I found:** B5 PASS with no binding objection. Every new or changed `unsafe` site (`mtf_avx2_compact`, `front_avx2_u8`, and the research-only fold kernels) stays within the bounds its argument states, and I checked each one independently. I also reproduced the author's tests at the exact head: the release lib suite (248/0) and Miri with AVX2 on (6/6, and 3/3 for the fold). I added tests of my own. A Miri probe of the 64-byte run store at every nearby `max_len` passed. A 40,000-block randomized differential of the compact runs front against the `u16` front gave identical results, with the AVX2 Pass 2 completing on 12,875 blocks. The author's MTF parity test passed when rerun with a new seed and 200,000 cases.

**Findings:** F1 is not a safety defect. A valid block whose literals are all symbol 256 makes the compact handover buffer 2.83× the `u16` buffer (5.09 MB against 1.80 MB). Recycled buffers keep that capacity. The growth is bounded but not disclosed, so I recommend disclosure in the 0.5.29 notes or a follow-up to bound `pos256`. F2 concerns sequencing: #3397's NEON MTF and runs front read `u16` symbols, so whichever of #3397 and #3399 merges second must re-port those two kernels.

**What changed:** the review record and its probes; this delta. The review is posted on #3399 as review 6347865348.

**What's next:** integrate #3399 after 0.5.28 is published (candidate validation defers performance-input merges until then), towards 0.5.29, under the ordinary exact-head gates. That step is independently takeable through the re-entry command the brief gives.

**Incidents:** none.
**Utility:** 3 | It clears the last B5 gate on an ADOPT-verdict production candidate for 0.5.29.
