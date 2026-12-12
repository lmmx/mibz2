claim: grothendieckian-synthesis--tier-phase-hybrid-scaling
by: codex
outcome: done
evidence: research/synthesis/tier-phase-hybrid-scaling/ (protocol 96e11e9bf; source c3f6f0b5fb08df07b56e0ce61980139085f91b16; check.py, summary.csv, rounds.csv, manifest.json; role_lock.py and certificate)

**Question:** journal T27's phase/stretch/hybrid comparison on four-letter tiers
through k=48 and 64, with exact itinerary first returns.

**Result:** the phase-first compatible end-stretch hybrid improves phases, but
fails the frozen finite rounds/log2(n) extension rule for all three seeds. At
k=64, phases take 43 rounds and 2,383 productions; stretches take 26–27 and
1,067–1,106; hybrid takes 30–32 and 1,298–1,497. All 56 runs stay within initial
band count and have no fallbacks. This is finite negative evidence, not a proof
against O(log n); the hybrid ratios fall from k=48 to k=64.

**Concrete obstruction:** one eight-row state has phase-role-compatible removal
mass at most three, but an unrestricted legal band-neutral batch removes four.
The certificate rules out fixing that state merely by sampling more completions
of the already committed phase roles. A policy allowed to replace initial phase
choices is a distinct unmeasured next question.

**Validation:** 116 small single-cycle columns × three policies, plus 56 tier
runs; 1,978 rounds checked directly against original-permutation first returns,
full label itineraries and coverage. Control summaries match journal references.
187 diagnostic pair states checked; the alternative certificate also passes the
original-coordinate oracle. Standard-library Python only; no production change
or physical performance claim. `frontier.py check`: 0 errors, 0 warnings before
this delta; rerun at the final head.

**Recovery sensed:** #2253's take-review was attempted first and refused for a
live bootstrap-recovery-admission path overlap; no reservation was taken there.

**Next:** the exact policy and counterexample are available to constructor
research. No workstation job or adoption is registered by this result.

**Incidents:** none.
**Utility:** 2 | Extends the journal's finite screen and supplies a checked local
obstruction to compulsory phase-first role completion.
