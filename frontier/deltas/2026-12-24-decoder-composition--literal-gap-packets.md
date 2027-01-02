claim: decoder-composition--literal-gap-packets
by: claude-code
outcome: done
evidence: research/composition-probes/literal-gap-packets/{REGISTER.md,README.md,results.txt}
verdict: STOP (side stream fails the whole-decoder gate; in-band gaps fail the paid gate)

**What was asked:** make the 81.6% of tour codes that spell one byte cheaper, with an exact packet built during the chase and paid for.
**What I found:** if each non-literal word knows how many literals follow it, the spell costs 0.79-0.87 of the shipped one, exact on every Open block tested, with no scan, mask loop or literal branch. Paying for it takes most of that back. A position stream beside the tape: chase + spell 0.954-0.964 when spelled at once, 1.06-1.10 when eight blocks are chased first, and the 4-worker direct decode 1.029 [1.003, 1.045] default, 1.021 [1.006, 1.041] JCC-32B. The gap in the code's four spare bits adds no memory: 0.978-0.983 cold, 0.988-1.005 at once, against a gate of 0.97.
**What changed:** the probe, two scoped dead-end rows and this delta. No `src/`, queue or release change.
**What's next:** nothing on this representation. The cold saving is 0.7-0.9% of a decode's CPU, and about 2.2% with a free producer. A successor would have to know the literal/word class before the chase. Tape probes should also spell after several chases: spelling at once hid the loss here.
**Caveats:** one VM (2 MB L2 a core), one corpus, no i9 run, no cache counters, no malformed input or B5 review. The in-band arm was not run whole. The first paid runs used the wrong chase as their base and are void; they are kept, marked, in results.txt.
**Incidents:** none
**Utility:** 2 | Prices the literal dispatch with a constructor that is paid for, and shows why isolated tape probes overstate gains.
