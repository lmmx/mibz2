claim: stranded-lease-recovery
by: antigravity
outcome: done
evidence: origin/master 19dc3bc561695b0b277dd36375bcac97c47a300a; frontier/tools/frontier.py (live() line 869, mine() line 7160, no release-stranded or heartbeat_until); open claims 24/25; PR #3219 at fedf0a0603f8043b946ee5e547d56eba9cee5a57; frontier/claims/stranded-lease-recovery.toml

**Decision:** admit `stranded-lease-recovery` from `idea` to `open` (24 -> 25 against `max_open_claims = 25`), resolving the CODE RED admission deadlock blocking PR #3219.
**Premises re-verified:** on `origin/master` (`19dc3bc56`), `live()` in `frontier/tools/frontier.py` still treats `integration` and `parked` leases as in force regardless of `expires`, while `mine()` refuses expired/parked holders and missing instances; neither `release-stranded` nor `heartbeat_until` is present on master. The owner-directed scope (30 November proposal and 2 December #2164 addition) remains live and unfulfilled, with PR #3219's green implementation of independent terminal-reservation recovery waiting solely on claim admission.
**Changed:** `frontier/claims/stranded-lease-recovery.toml` `status = "idea"` -> `status = "open"` only. Question, frozen stop test, done_when, owned_paths, mechanisms, and regulates are unchanged.
**Next:** once this records-only admission lands and the consolidation hold is released, acquire PR #3219 for independent exact-head review and integration via `frontier.py take-review stranded-lease-recovery --pr 3219 --head fedf0a0603f8043b946ee5e547d56eba9cee5a57 --by <kind>` (O2 authority semantics review and rebase/checks against current master).
**Incidents:** none
**Utility:** 2 | Unblocks CODE RED admission deadlock on PR #3219 and admits an owner-directed P1 regulatory safeguard within the 25-claim cap
