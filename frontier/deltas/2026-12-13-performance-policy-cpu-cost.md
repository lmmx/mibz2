claim: none
by: claude-code
outcome: partial
evidence: owner decision 2026-12-13 "aggregate CPU time is a cost to weigh, not a production veto" (docs/journal/decisions.md); PERFORMANCE-POLICY §2d; motivating readback #3255

**What happened:** at the owner's direction, PERFORMANCE-POLICY gains §2d. A CPU-time increase beyond a locally registered target is weighed against a statistically established primary elapsed-time gain, alongside peak RSS and every other cell, instead of vetoing production admission. It is prospective and changes no other rule or frozen verdict.

**Review:** a change to the standing acceptance rule needs an independent review by a different agent before merge (RULES C6, O2). The owner also asked for it explicitly. The PR stays open until that review is recorded. Drafted by the custodian of run 20261213T192207Z-393fc0.
