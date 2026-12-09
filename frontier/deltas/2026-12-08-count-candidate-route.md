claim: decoder-composition--count-candidate-route
by: claude-code
outcome: done
evidence: research/composition-probes/count-candidate-route/README.md; findings.tsv; data/run1-blocks.csv, data/run2-blocks.csv (SHA256SUMS)

**Question:** Journal task T7 (routing and spelling, 8 December): in Rust, acquire every RLE1 count of a block before BWT inversion (backward search of x⁴, four Ψ moves, links, greedy chains), exact against the shipped walk and unrle, priced against the shipped RLE1 pass, with r̂ = r certified.
**Result:** Exact on all 431 Wikidata x1 blocks and all 26,927 small cases; reproduces the C++ census (12,026 counts, 96,205 Ψ moves on the 233 large blocks). r̂ = r on every block. Over a run index the route costs 7.56× `rle::unrle` (22.0× from the column): not cheaper. Over the Ψ table the column path already builds, with rank as a binary search of the byte's bucket, it costs 2.45 ms against unrle's 10.32 ms (R 0.237), giving the count rows and the exact decoded length before the walk.
**Obstruction:** Index construction, not search, was the cost; Wikidata's RLE1 pass is nearly a copy.
**Scope:** Development host, single thread, contract frozen before timing (the table arm frozen after run 1, before its timing). Column path only; the run-record path's LF table is not priced. Knowledge, not a replacement for expansion.
**Next:** Measure how much of unrle is discovery, and whether a consumer (output origin, cuts) gains from length and count rows known before inversion; price a rank search over the LF table of `src/runs.rs`.
**Sensed:** CODE RED #2253 take-review refused on the parked bootstrap-recovery-admission lease; took the routine's preferred T7.
**Incidents:** none
**Utility:** 2 | A cheap exact pre-inversion operation with its correct lookup, and the negative price of indexing for it.
**Enjoyment:** 3. **Strain:** 1.
