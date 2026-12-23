claim: explore--huffman-mtf-handoff
by: claude-code
outcome: done
evidence: docs/journal/2026-12-22-huffman-mtf-handoff.md, research/explorations/huffman-mtf-handoff/ (plan c3f387f293, before timing), base be447b48

**What was asked:** can a different Huffman to MTF/RLE2 handoff delete enough work to matter for full decode, with both stages priced together?
**What I found:** no; STOP on the bound. If finished (rank, run length) pairs cost nothing to compute, they save 1.1–1.8% of the warm block worker on Open Wikidata and 0.9–1.1% on text (VM). At i9 prices that is 3.4 of 197.86 ms at one thread, 1.6 of 98.64 ms at ten, and about 1.7 of 256.95 ms in `decode_parallel`. Wider table entries alone cost 2.7–3.1 ms at one thread, and only 3.0% of runs close inside one lookup.
**What changed:** the journal entry, the probe and its results, one row in `frontier/dead-ends.tsv`. No `src/`, queue or release change.
**What's next:** nothing is queued. The entry gives the producer-only test that would reopen this: at most 0.12 ns a lookup, 4 KiB table kept.
**Caveats:** no kernel was built, so nothing was tested on malformed input. The i9 figures are shared prices applied to VM fractions. The `decode_parallel` figure borrows the warm pool's CPU-to-wall factor.
**Incidents:** none
