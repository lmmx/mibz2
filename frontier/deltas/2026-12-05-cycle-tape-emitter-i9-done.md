claim: decoder-composition--cycle-tape-emitter-i9
by: claude-code
outcome: done
evidence: receipts/bench-cycle-tape-emitter-i9-text/20261205T074850Z-77dd7a9e223b/, receipts/bench-cycle-tape-emitter-i9-smt/20261205T075205Z-77dd7a9e223b/, receipts/bench-cycle-tape-emitter-i9-rep/20261204T204722Z-84f49486232e/ (origin/evidence); research/composition-probes/cycle-tape-emitter-i9/README.md, findings.tsv

**What was asked:** an independent physical i9 experiment drawing on the 4 December compositions, carried through to readback and evidence-informed variants within its budget.
**What I found:** inside the shipped parallel pipeline at equal total-thread budgets:
- The #2489 cycle-tape Open emitter is 10.8% faster at 1 thread, decays monotonically, is neutral at 10, and is persistently 1.5-3.9% slower from 12 to 20 threads with +8-16% RSS: a shared-L3 crossover between 10 and 12 threads.
- The zero-heap decoupled chunk emitter TRANSFERS: it never harms on Wikidata (1-20 threads) or on the text guard, and wins 2-5% at most counts on less CPU and less RSS.
- All four attempts were complete and byte-exact. The first was VOID by its A/A rule; the variants that followed were valid.
**What changed:** recorded the guard and crossover readbacks, the conclusion and three findings rows. The investigation is closed at 1368 s of its 2400 s.
**What's next:** nothing within this investigation. A production port of the chunk emitter would be a separate B5/C6 route on the shipped default policy's grid. A cycle-tape design would need a worker-count gate or a smaller tape.
**Caveats:** these are diagnostics with explicit eager workers, not the default policy. There were no counters, so the L3 mechanism is inferred. The text guard is coarse (15-24 ms walls).
**Incidents:** none beyond the lapsed-hold re-acquisition already recorded.
