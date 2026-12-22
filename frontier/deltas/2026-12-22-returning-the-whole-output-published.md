claim: returning-the-whole-output
by: claude-code
outcome: done
evidence: docs/site/blog/2026-12-22-when-returning-the-output-becomes-the-bottleneck.md; docs/scripts/figures_returning_the_output.py; bench/release-decode-parallel-x4/; bench/release-decode-parallel/

**Published:** "When returning the output becomes the bottleneck", the first of the two owner-commissioned articles. The second, frontier/blog/output-tail-as-scratch.toml, may now publish and add the reciprocal link in section 3, where the deferred interval tour is introduced.
**Checked:** the four released-tag x4 comparisons and the 0.5.26 and 0.5.27 whole-run records were recomputed from their archived rows. 0.5.35 was published at 11:05Z on 22 December without a whole-output measurement, so the post names it as unmeasured; add its x4 row once bench-release-decode-parallel-x4 reads back.
**Card corrected:** step 5 is released and measured (0.5.33). In 0.5.31 a private buffer still held each block's text before its last expansion, and in 0.5.32 the fused blocks were finished there and copied; only 0.5.33 spells them once, in place.
**Two clocks:** 0.5.34's release notes and docs/site/getting-started/which-api.md give decode_parallel 265 ms (3.16 GB/s) on Wikidata x4. That span includes reading the file, a serial hash and the free. The call alone is 142.4 ms (5.89 GB/s). which-api.md sets the first figure in one table with the readers, whose hash overlaps their decoding; not changed here.
**Open:** the matched i9 cost of fresh output memory; reuse with a buffer that grows; what giving up at 1 GiB costs.
incidents: none
