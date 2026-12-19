claim: hot-loop-chain-huffman
by: claude-code
outcome: done
evidence: docs/journal/2026-12-19-hot-loop-chain-huffman.md; research/explorations/hot-loop-chain-huffman/ (harness, verbatim copy, V1-V9, frozen contract, 15-round screens both builds, llvm-mca, Callgrind audits, per-block cost model); 9 dead-ends rows

**What was asked:** the elimination-chain critical-path screen applied to `Huff::decode_run`: llvm-mca bottlenecks, a spill/partial-STLF/reloaded-state audit, at least four variants timed against a verbatim copy in two builds.
**What I found:** none of the elimination-chain hazards is on this loop's critical path. The 4-lookup batch (93% of lookups, 84% of instructions on Wikidata) is bound by the bit-buffer chain: `shr`, the 5-cycle root-LUT load, `shlx`, 7 cycles a lookup (llvm-mca: 95.65% register dependency, Block RThroughput 12.3 against 32.6 cycles). Nine variants, all exact on 431 Wikidata and 52 text blocks; no median beats the 0.970 bar in either build (V1-V6 within ±1.5% of A; V7-V9 1-9% slower). Zero keepers. New: a per-block fit (R² 0.995) prices each coalesced selector run at 43-59 ns on top of 1.05-1.15 ns a symbol, 22-30% of Wikidata Huffman time. V7-V9 moved that price into the per-symbol cost (per-run 33 ns, per-symbol 1.34-1.39 ns) but could not remove it.
**What changed:** journal entry, the exploration directory, 9 dead-ends rows; claim marked done. No `src/` change.
**What's next:** nothing under this claim. A scanner redesign (second stream, different coalescing, a table switch outside the 14-register loop) should be priced against the run cost; the cost-model method needs no hardware counters.
**Caveats:** VM only (Emerald Rapids cores, ~3.0 GHz, no counters); the run cost's two fits differ (43 vs 59 ns) through symbol/run collinearity; text runs are one group long, so the fit is Wikidata only. llvm-mca's Skylake model charges eliminated `mov`s.
**Incidents:** none
**Utility:** 1 | closes the Huffman loop as a spill/STLF target and prices its run boundary for later scanner work.
