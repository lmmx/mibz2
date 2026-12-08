claim: performance-tradeoff-pressure
by: claude-code
outcome: blocked
evidence: frontier/claims/bootstrap-recovery-admission.toml (owned_paths include frontier/tools/pressure_relief.py; hold live until 2026-12-07T06:09Z; PR #2291); #2532 merged a20caf6e; frontier/deltas/2026-12-06-performance-tradeoff-auxiliary-class.md

**What was asked:** take one, preferring workstation supply. #2592's frozen and reviewed A6b i9 recipe waited only on admission, and all 12 of 12 `max_open_claims` slots were taken.
**What I found:** this claim has one step left, the `pressure_relief.brief_lines` activation hook. Its 6 December delta says the hook waits for the release of `bootstrap-recovery-admission`'s hold on `frontier/tools/pressure_relief.py`. That claim owns the file and holds it live, with #2291 in progress. The inert classifier and all three evidence classes are merged (#2532).
**What changed:** `status = "blocked"` with `depends_on = ["bootstrap-recovery-admission"]`, plus a dated note in the question. The stop test, done_when, priority and owned paths are unchanged. The independent review of the `auxiliary` class's gate semantics stays in this claim and comes before the activation.
**What's next:** reopen this claim when `bootstrap-recovery-admission` releases `pressure_relief.py`, then review and activate. The freed slot goes to `a6b-overlay-dict-route-scoped-rescue` in a separate admission PR (#2606).
**Caveats:** this is a status decision only. It adds no new evidence.
**Incidents:** none
**Utility:** 2 | Frees one admission slot without losing any work, and records the real blocker.
