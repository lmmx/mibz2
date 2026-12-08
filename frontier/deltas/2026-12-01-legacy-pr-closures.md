claim: legacy-pr-closures
by: owner-authorised maintenance
outcome: done
evidence: docs/journal/2026-11-26-open-prs-triage/README.md; #957; GitHub PR closure records and preservation comments

**What was asked:** Execute the reviewed closure decisions, without creating another work task or removing preserved research.

**Disposition:** On 1 December 2026 the owner authorised the batch. All 49 remaining PRs were closed unmerged with the audit's pointer comments and matching audited head pins. Child PRs #656 and #659 closed before #653; #654 was already closed. The closure API did not delete or rewrite any branches or tags. No changed heads were skipped. The final open-PR query returned 50 PRs (100 at the first snapshot; concurrent #2024 also left the open queue). #145, #909 and #917 remain open, as do the merge/salvage candidates outside the audit's closure scope. No peers or new claims were recruited or created.

**Closed (49); skipped: none.**
#313, #497, #553, #562, #590, #604, #607, #609, #612, #635, #640, #652, #653.
#656, #657, #659, #664, #666, #707, #720, #722, #725, #734, #735, #740, #741.
#742, #746, #749, #765, #770, #771, #778, #781, #782, #783, #784, #787, #821.
#835, #838, #841, #843, #846, #849, #850, #862, #889, #932.

**Full preserved receipt:** [all 49 verified heads and branch names](../../docs/journal/2026-12-01-legacy-pr-closure-receipt.md). The original detailed receipt is preserved there verbatim; this delta is its compact index.

**Caveat:** The audit gives abbreviated pins for many PRs; the full heads above are the observed matching GitHub heads. GitHub's close operation does not expose an expected-head CAS; closure heads were checked against the audit and verified again in the closed PR listing. The PR closure operation did not modify any Git ref. This is a terminal execution receipt, not an invitation to reopen the triage.
