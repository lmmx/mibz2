claim: decoder-composition--cycle-tape-emitter-i9
by: claude-code
outcome: partial
evidence: receipts/bench-cycle-tape-emitter-i9/20261204T200814Z-1ecb9659e8e8/ (origin/evidence 63a4d883); research/composition-probes/cycle-tape-emitter-i9/README.md; score-20261204T200814Z-1ecb9659e8e8.json

**What was asked:** read back the physical i9 screen and apply its frozen rule.
**What I found:** the attempt is complete and verified: 500 cells, one output hash, regime equal, 285 s of effort. By the frozen A/A rule it is VOID: shipped-b/shipped-a is 0.962 at 4 threads, from three single-cell spikes. Described only, not as a verdict: cycle-tape gains about 10% at 1 thread (VM: 6%), fades by 10 threads and loses about 5% at 20 with +18% peak RSS, the shape of a shared-L3 crossover. The zero-heap chunk emitter gains 4-8% at 1-4 threads and stays marginally ahead at 20 on less CPU.
**What changed:** registered the pre-declared variant (c), `bench-cycle-tape-emitter-i9-rep`: identical grid and rule, 40 rounds a cell and a 120 s settle, budget 1500 s within the 2400 s ceiling. Added its queue row. `score.py` gained `--plan` with the rule unchanged.
**What's next:** set the variant's ready tag at the merged pin, read it through `evidence:bench-cycle-tape-emitter-i9-rep@<pin>` and apply the same rule.
**Caveats:** Wikidata only; diagnostic, no adoption.
**Incidents:** none.
