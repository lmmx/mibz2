claim: admission-completion-deadlock
by: claude-code
outcome: partial
evidence: branch frontier/admission-completion-deadlock; tests/test_frontier.py TestCompletionAdmission (five fixtures frozen before the behaviour was accepted); live read-only grant check against origin at 9ddd61d8
verdict: Implemented and tested; awaiting independent exact-head review of the authority/gate semantics before merge.

**Change:** an investigation lease may now own `bench/workstation-queue.txt` exclusively, for at most six hours, for exactly one row: its own registered recipe at an exact reviewed pin (`claim PROGRAMME --investigation SLUG ... --queue-row RECIPE --pin SHA --pr N --review ID`, or `renew ID --session S --queue-row ...` for a live lease). Acquisition verifies from origin that the recipe is registered for that investigation (a `bench/cooperative/<recipe>.json` declaring it, or the single waiting run card on master whose question names it, with the pin among its frozen pins), that the named review is at the exact head of the named PR with no review there requesting changes, that no `run-receipt/<recipe>/<pin>` tombstone exists, and that master's queue neither lists the recipe nor already has a row for the investigation. No claim is opened and `max_open_claims` is not read. Quiet/drain, flags, the live-hold budget, the conflict test (any other live queue owner refuses, both ways) and every check on the ready signal itself are unchanged. `frontier.py workstation` lists such a waiting card as a **completion** (eligible, held or blocked), not as an admission. bench/cooperative/LIFECYCLE.md §3 and §8 and frontier/OPERATIONS.md say the same.

**Live check (read-only, no lease written):** at 9ddd61d8 the projection reports `Completion (eligible; not admission): compact-flat-pshl-i9-queue runs bench-compact-flat-pshl-i9 for decoder-composition--compact-flat-production-port`. The grant accepts pin 35f2ffb7, PR #3207 and review 6320620950, and refuses review 1, pin 5650ef3a (not frozen by the card) and the Flat/Tour recipe for that investigation (not registered). The Flat/Tour card is already queued (#3211), so it is no longer listed.

**Sensing discrepancy:** every reading path (`check`, brief's consolidation overview, `workstation`, `swarm.py regulate`) counts `status == "open"` over frontier/claims and reads 14 at 03c1762e, 96fcdf69, 83b11671 and 56f1d7fa; no tool prints 15 of 15 for those states. The registering participant's 15 is not reproducible from any tool reading, so no reading defect contributed. The deadlock was procedural: the documented route sent completion through ordinary admission.

**Ceiling:** with this change a reviewed experiment no longer needs an open-claim slot, so the temporary 25-claim ceiling (56f1d7fa) is not needed for this obstruction. Restoring 15 is the owner's decision.

**Next:** independent exact-head review; then merge with the head-SHA checks.
