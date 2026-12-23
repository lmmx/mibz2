# 22 December 2026: the 4,876 versus 3,553 band gap, resolved; the Lean module integrated

claim: explore--psi-closure-decay
by: claude-code
outcome: done
evidence: PR #3878; docs/journal/2026-12-22-psi-closure-decay.md section 8; research/explorations/psi-closure-decay/shipped-bands/; research/lean-bwt/LeanBwt/LiteralMonotone.lean; docs/site/stages/wiring.md

**What was asked:** reconcile the replica's 4,876 bands per block with the cost map's 3,553 on exact shipped 0.5.35 inputs, split literal and non-literal and before and after sealing, correct the definitions, integrate the Lean theorems through independent review, and reopen performance work only for substantial new avoidable work.
**What I found:** Sealing is node (3,502.6 per Wikidata block) intersected with terminating-byte bucket (50.5 splits) and coalesces nothing: 3,553.0 bands, 55.4% literal carrying 81.6% of rows, and the cost map's `bands` column equals it on 233/233 blocks. The replica bucketed by the source F-byte, not the terminating byte, so it had 2.4x the non-literal bands (3,843 vs 1,583) and its literal count was lower because it merged continuations that the shipped seal keeps (1,033 vs 1,970). 918 literal bands per block (25.8%) are continuations; merging them makes the shipped wiring kernel 13% cheaper on Wikidata and 9% on distinct blocks, 3.5-8 ns per removed band, about 0.3-0.55 ms wall gross. Not a lead.
**What changed:** journal section 8 (and section 7.1's open caveat resolved); `shipped-bands/` receipt with the instrumentation patch and logs; wiring stage page (band definition, literal split, the 17 ns/band coefficient marked pre-branchless, three lever rows, three Lean rows); atlas entries; the reviewed Lean module `LeanBwt/LiteralMonotone.lean` added to the library with one root import.
**What's next:** nothing from this claim. `hot-loop-chain-wiring` still owns the wiring loop; if it prices a band-merging seal it should use 3.5-8 ns per removed band, not 17.
**Caveats:** timings are one pinned VM core, warm cache, per-block minimum; the seal-side detection cost of continuations is not measured; the instrumentation is a scratch patch against the tag, not production code.
**Incidents:** none
**Utility:** 1 | resolves a standing discrepancy and corrects a cost-model coefficient; no speedup.
