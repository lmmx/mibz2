claim: decoder-composition--cycle-tape-emitter-i9
by: claude-code
outcome: partial
evidence: receipts/bench-cycle-tape-emitter-i9-rep/20261204T204722Z-84f49486232e/ (origin/evidence 37dc51d4); research/composition-probes/cycle-tape-emitter-i9/README.md, findings.tsv, score-20261204T204722Z-84f49486232e.json

**What was asked:** read back the variant (c) physical i9 run after the first attempt's VOID A/A.
**What I found:** the run was valid: 1000 cells, one output hash, and the A/A and vendoring controls in band. Under the frozen rule, the zero-heap chunk emitter TRANSFERS (wins at 1/4/8/20, neutral at 10, 3-6% less CPU, no extra RSS). The cycle-tape emitter shows an L3-CROSSOVER at 20 threads: it is 10.8% faster at 1 thread, declines monotonically, is neutral at 10 and 2.6% slower at 20 with +16% RSS at equal CPU. The finding is in `findings.tsv`.
**What changed:** recorded the readback and findings. Registered the two pre-declared next experiments with frozen rules: a text workload guard (`bench-cycle-tape-emitter-i9-text`) and the crossover grid at 10-20 threads (`bench-cycle-tape-emitter-i9-smt`), together within the 2400 s ceiling (1727 s). Added both queue rows. `score.py` gained guard and crossover modes, with the transfer rule unchanged.
**What's next:** set both ready tags at the merged pin, read both through their exact-pin continuations, and apply their rules.
**Caveats:** this is a diagnostic with no adoption. The pipeline is explicit eager workers, not the shipped default policy, and no counters were taken.
**Incidents:** my hold lapsed during a usage-limit interruption (02:44Z) and was re-acquired at 07:26Z before any consequential action. Nothing was lost; the returned evidence waited on the evidence branch.
