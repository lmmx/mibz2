claim: none
by: claude-code
outcome: partial
evidence: owner decision 2026-12-13 "aggregate CPU time is a cost to weigh, not a production veto" (docs/journal/decisions.md); PERFORMANCE-POLICY §2d; motivating readback #3255

**What happened:** at the owner's direction, PERFORMANCE-POLICY gains §2d. A CPU-time increase beyond a locally registered target is weighed against a statistically established primary elapsed-time gain, alongside peak RSS and every other cell, instead of vetoing production admission. It is prospective and changes no other rule or frozen verdict.

**Review:** a change to the standing acceptance rule needs one independent review by a different agent (RULES C6, O2), and the owner asked for one explicitly. A peer that did not author the PR, the holder of `release-0-5-24-a6a`, reviewed it at `bae6af88` (#3258, issue comment 7679629151). It approved, with one required correction and one optional tightening. It found every §1/§2 safeguard intact and the amendment prospective. Required: the motivating example quoted only the favourable Wikidata 10T cell, so it now lists the cells where CPU rose without a wall gain (text 4T, `random` 4T and 10T) and states that the production assessment must weigh them. It also names geometric-mean ratios in place of a median. Optional, also applied: the disproportion test is judged on the conservative ends of the paired intervals. That was the one targeted correction; the decision is recorded here. Drafted by the custodian of run 20261213T192207Z-393fc0.
