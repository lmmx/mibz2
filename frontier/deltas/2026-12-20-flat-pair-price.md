claim: decoder-composition--flat-pair-price
by: codex
outcome: done
evidence: docs/journal/2026-12-20-decoder-algebra.md, research/composition-probes/flat-pair-price/{README.md,forecast.json,results/}, research/composition-probes/decoder-algebra/{PaidPairs.lean,pair-ranking.tsv,pair-summary.json}

**STOP on price.** P33 avoids 6,405,384 tape bytes per Wikidata copy
after 38,730 cached resolutions. Through seal it costs 1.0943× default
and 1.1697× jcc32 the time of the #3812 retained worker without FlatQ.
Ten-thread ×4 i9 projections 100.027 / 101.408 ms vs 98.552 / 98.646 ms
forecast, pin 90c711f875f14a39f96aa0f709f6cbe6b8cb3410. On the historical
FlatQ intercepts only, 95.969 / 97.742 vs 94.494 / 94.980 ms.

Frozen prior 247224c9d2b88ba635220b1be2a70ec64d4458cc. Scoring lock
a40ffcd0e235d15fd00877bc611dba030c83aee8. All 11 arms passed 233/233
words, destinations, output and CRC in both builds. Linked ISA and
loop checks before timing. Pinned CPU 2, 22 balanced sweeps. All 12
pair medians lose to their matched loops across thresholds 17/33/65
and the two builds. Reused the hill harness with full construction
and destination assignment. Safe Rust additions only.

**Keep the law.** The online scan preserves the elimination trace,
cached sealing preserves the exchange and the checked decoder agrees.
204 Lean-certified equations give 80 programs. Two physical prices per
pair term, overlap enabled, 140 priced rows per build. None clears 3%.
No candidate, prototype or physical recipe. No change to the 198
non-Open blocks. The programme stays open.
