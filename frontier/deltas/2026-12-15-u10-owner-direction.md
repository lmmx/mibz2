claim: u10-one-thread-port-production
by: claude-code
outcome: partial
evidence: owner direction 15 December 2026 (docs/journal/decisions.md, #3389); [C6 delta](2026-12-12-u10-one-thread-port-production-c6.md); PR #3047 at `2d5a3fcee6e17df2e84f879d815e4a6194ac1b75`

**What the owner decided.** The card's `needs_louis` asked for a §2 disposition of the first paired CI bench's records/2 wall point on #3047 (+11.57% [−7.22%, +34.18%]) and recommended deferring it through the release gate. The owner's overnight direction of 15 December names this claim first: "Complete the existing production candidate, update it against current master, obtain independent review, run its physical adoption screen and ship if accepted." That takes the recommended route. The `needs_louis` is therefore answered and cleared.

**What it does not grant.** No scoped §2 exception. The refreshed head (#3047 rebased on current master; the rebase is clean) gets a fresh paired CI bench and the physical adoption screen. If records/2, or any other §2 primary loss, recurs beyond noise on the refreshed head, adoption defers again and `needs_louis` is reinstated with that evidence. The frozen `stop_test`, `done_when`, B5, C6 review, CI and release gates are unchanged.

**Next:** recover the parked reservation (`take-review --recover`), push the rebase to #3047, and carry it through review, the adoption screen and release.

Utility: 2 | Unblocks the owner's first-priority production candidate without relaxing any gate.
