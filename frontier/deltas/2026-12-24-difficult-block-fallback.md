claim: decoder-composition--difficult-block-fallback
by: claude-code
outcome: done
evidence: research/composition-probes/difficult-block-fallback/ (README.md, PREDICTIONS.md, results/), source 8cc3954e; rounds 1 and 2 frozen on origin before their downloads

**What was asked:** make difficult real blocks cheaper, those refused by Open or barely admitted, with a full-call budget on distinct Wikidata.
**What I found:** there is no such budget. 288 windows across a whole dump hold 9,849 full blocks and none is over the 0.27 n cap (95% upper 0.030% of blocks, 1.03% of windows). Twelve have their capture declined. All work off the program is 0.25% of one-core block time. The refused blocks of #3932 and #3935 are at the very start of the dump, whose first 60 MiB is nearly twice as dense (0.224 n retained against 0.123). The benchmark file (0.127 n) is typical of the dump.
**What changed:** the record, with a hashed window list usable as a representative distinct corpus; one dead-ends row; a premise and note on `open-build-once`. No `src/`, queue or recipe change.
**What's next:** `open-build-once`: judge #3935's 0.30 n cap knowing its gain is confined to the start of a dump, at most about 0.1% over a whole one; its first two commits stand on their own rule. Recipes that say "distinct Wikidata" and use the first 1,200 blocks should say prefix, or use the windows.
**Caveats:** one dump, 0.48% of its bytes; VM times weight exact counts. English Wikipedia articles spend 99% of block time in the fallback, and that is not closed here.
**Incidents:** none
**Utility:** 3 | stops a line of work on a cost the dump does not have, and corrects the corpus behind it.
