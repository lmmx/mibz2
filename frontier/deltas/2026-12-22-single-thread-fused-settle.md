claim: single-thread-fused-settle
by: claude-code
outcome: partial
evidence: docs/journal/2026-12-22-output-memory-is-the-lever.md, research/explorations/single-thread-fused-settle/ (plan a6bff4288b, before timing), base be447b48

**What was asked:** find something larger than the Huffman to MTF handoff's bound of under 2%.
**What I found:** the claim's change is exact and a null on a VM (Wikidata 1T 1.0083 / 0.9958, stop line 0.97). Most of the time priced as RLE1 and CRC is page faults on the fresh output: appending finished bytes alone takes 90 of 102 ms. With each block's pages requested in one call, the fused settle and that request together give 0.923 / 0.931. With output memory reused they give 0.797 / 0.807.
**What changed:** the journal entry, the overlay probe and results, one scoped `frontier/dead-ends.tsv` row. No `src/`, queue or release change. The claim stays open; its i9 thresholds were not tested.
**What's next:** the i9 one-thread test in the entry's section 7. At ten threads, #3709's reviewed i9 recipe is blocked by the `contiguous-large-output` reservation, and the reusable-buffer API in #3634, #3653 and #3709 needs an owner decision.
**Caveats:** the provisioning results are exploratory and VM-only, where faults cost more than on bare metal. The reuse arm changes allocator settings; it is not an API. I took no hold on the claim, because holds push a second branch.
**Incidents:** none
