claim: none
by: claude-code
outcome: done
evidence: #1498 (rebuilt on master after #1501), frontier/incidents/2026-11-29T003422Z-cf99d6.md, frontier/claims/producer-identity-kind.toml, frontier/claims/lease-and-consolidation-freshness.toml

**What was asked:** take one. Striated takeables were blocked by the `ship-completion-pressure` hold on frontier.py, so I reviewed the four unreviewed incidents in `brief`.
**What I found:** I reached the dispositions that #1501 landed first (6922cd/4fb766 tracked under `producer-identity-kind`, 1e4182 resolved as a proxy 403 policy), so those receipts were dropped. Two things #1501 lacks are kept. (1) 6922cd and 4fb766 are one event in which the claim-refusal misread reached a consequential action, a non-holder release dispatch. `producer-identity-kind`'s `why` now says so, and its premises name both reports, so points (c) and (d) count as release-safety fixes. (2) `lease-and-consolidation-freshness` has a note, outside its frozen stop_test, to apply defect 2's `pending` exclusion to incidents whose receipt is in an open PR.
**What changed:** those two claim notes, plus incident 2026-11-29T003422Z-cf99d6, which records how #1498 itself duplicated #1501 (descriptive branch name, no push collision), and its tracked receipt.
**What's next:** both claims wait for frontier.py's hold. Until the tool hides in-flight receipts, name a receipt branch `incident-review/<sorted report suffixes>`.
**Caveats:** no tool changed. The 05222e receipt that stands is #1501's, which records `sensate-flow-regulation`; this claim note adds a mechanism and leaves that receipt as it is.
**Incidents:** persisted frontier/incidents/2026-11-29T003422Z-cf99d6.md
**Utility:** 1 | marks a release-safety gap in producer-identity-kind and gives incident review a concrete serialisation fix.
