claim: retire-coordinator-channel
by: claude-code
outcome: done
evidence: PR #2401 head 5707ec70 reviewed; fixes in the following commit

**What was asked:** an independent exact-head review of PR #2401 by an agent other than its author, because the PR changes protected workflows, the queue tooling and authority documents (RULES, OWNERSHIP, PERFORMANCE-POLICY).
**What I found:** PASS-WITH-FIXES. No push is ever forced; publishing is append-only. The lock, the once-per-pin markers, HOLD and the exit statuses are unchanged. Repositories that still declare a notice issue keep working. RULES drifts 1–5 are correctly reverted, and no other row widens authority or relaxes a gate. Eight defects, all fixed:
1. O3 and A1 still let any third agent resolve a B5 objection. Both now defer to section D: the reviewer resolves it, or another agent only when the reviewer's session is gone.
2. The decisions.md and RULES entries cited issue #2393 for owner quotes that are not in its body. They now name the actual source: Louis's instruction in his own session, verbatim. Drift 6 takes the review's own recommendation under his delegation of routine implementation decisions.
3. A retried submission lost its attempt, and the reader asserted "no bundle archived". The retry hints now carry `WORKSTATION_ATTEMPT`, and the reader says "no evidence receipt".
4. `AWAIT_SUBMIT_NOTICES=0` did not reach a new pin's `just submit`. It now does, as does a waiter whose own start receipt failed (`WORKSTATION_NO_RECEIPTS`). Both are covered by a new test.
5. Receipt network calls now have timeouts: the manual start and end, and the legacy-link fetch.
6. The `coord.py head-sha` tests lost their only CI job with channel-routing.yml. They now run in frontier.yml.
7. #145 and #1065 cleanups are stated as done but happen after merge. Both are done immediately after this merges.
8. The captured legacy notice was linked without checking its age. It is now linked only if its bundle was archived during this attempt.
Nits fixed: docstring, temporary-file cleanup, and the `EVIDENCE_CHANNEL` fallback restored to `:-`. RULES' C1a wording now says "committed before the data".
**Caveats:** the "superseded" classification assumes one workstation, as the machine lock does. A run by hand on another machine would mark an older running attempt superseded; this is documented in the module.
