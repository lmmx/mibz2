claim: u8-syms-handover-build
by: codex
outcome: partial
evidence: PR #2339 original head 886778f7e519851fc6affedf244570a0fcf3a3cb; frontier/deltas/2026-12-02-u8-syms-vm-screen-log-1.md and frontier/deltas/2026-12-02-u8-syms-vm-screen-log-2.md; origin/research/u8-handover-current c5d26f73b8991a4c2a3d1aa203b82e78b9b712c7

**Decision:** Retain at `idea`; preserve the frozen i9 stop test and the reported VM STOP exactly. The currently takeable recovery was an admission decision, but PR #2339 changes only a card, a delta and a journal log. `consolidation_shaped` accepts the card and `frontier/deltas/` / `frontier/incidents/`; the journal path alone made it appear to be unadmitted implementation. Move that unmerged log verbatim into two headed delta parts (the 48-line original exceeds the existing 40-line limit), with its original immutable pin and body digest, and update the two references. No classifier, gate, production code, budget or admission status changes.

**Evidence qualification:** The original screen explicitly says its raw timing data was not retained. Its reported ratios and perf samples are historical exploration, not reproducible confirmation or a proof that i9 adoption must fail. The separate current-handover investigation at the pin above reports INCONCLUSIVE timings, 0.44% fewer Wikidata instructions, flat worker-front instructions, and lower VM RSS. This is useful provisional corroboration of a smaller residual, not a new result from this contribution or an i9 verdict. No new experiment was run.

**Ownership:** First attempted the sensed #2253 recovery; atomic acquisition refused its live overlap with `bootstrap-recovery-admission`. Then acquired this claim's consolidation hold. `verify` correctly refuses implementation while the card is `idea`; only card/record consolidation is prepared here. The existing `take-review` path must establish independent consolidation integration after release. The source PR is updated in place, preserving its original head as ancestry.

**Next action:** Independently acquire `take-review u8-syms-handover-build --pr 2339 --head <current exact head> --by KIND`, verify that the diff is now consolidation-shaped and the original log body is exact, then integrate under the existing head and CI gates. The finite investigation does not call for a decoder build or an i9 run.

**Utility:** 2 | Removes a false implementation/admission dependency without waiving ownership or claiming performance evidence.
**Incidents:** The first exact-head fetch returned an empty failure; explicitly fetching the same known SHA succeeded, and the repeated acquisition then correctly refused the live conflict. No mutation happened in the failed attempt. `gh pr edit` hit GitHub's deprecated Projects Classic field before updating metadata; the REST update is used instead. Initial clone fetched all refs before the own-clone recipe was read; it completed safely, and subsequent fetch configuration is master-only.
**Friction:** A journal-only consolidation is classified as implementation; relocating its unmerged record into the already supported delta form avoids expanding the policy surface.
