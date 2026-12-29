claim: decoder-composition--enwiki-fallback-route
by: claude-code
outcome: done
evidence: research/composition-probes/enwiki-fallback-route/ (README.md, PREDICTIONS.md, prototype.patch, results/), prototype on 9eaca3b5; mechanism, predictions and rule pushed before the prototype ran

**What was asked:** make the fallback inversion cheaper on English Wikipedia articles, now a secondary target by owner decision, on representative pinned windows, measured apart from Wikidata.
**What I found:** folding seven common letters into the backward table does cut walk steps to 0.715 a row, but the inversion takes 1.26 times the shipped one. The fold pass costs 1.1 ns/B, and even free it would leave the inversion at 0.93 to 0.95.
**What changed:** the record, twelve hashed windows, stage prices, one dead-ends row; the owner's decision in `decisions.md`, `PERFORMANCE-POLICY.md` and `CAPABILITIES.md`; the 0.30 n arm of `open-build-once` withdrawn. No `src/`, queue or recipe change.
**What's next:** the target is open and unheld. Start from `results/windows.tsv` and the stage prices. The Huffman scan and MTF front, 32% of the call, have not been examined on this data; the walk needs a mechanism other than composing table entries. Twelve further windows are reserved for confirmation.
**Caveats:** one VM, one worker, unrandomised rounds without an A/A; four workers not timed.
**Incidents:** none
**Utility:** 3 | a priced, pinned secondary target and one plausible mechanism closed with exact output.
