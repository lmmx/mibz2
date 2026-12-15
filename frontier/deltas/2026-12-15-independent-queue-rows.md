claim: independent-queue-rows
by: codex
outcome: done
evidence: #3445, frontier/tools/queue_rows.py, TestCompletionAdmission and TestQueueReconciliation

The release-0-5-29 hold excluded five completed investigations because it owned
the entire queue throughout publication. The owner asked on 15 December to
submit independent experiments behind it immediately. A verified completion
now reserves its own recipe for the existing six-hour bound. The admission
epoch still serialises ownership updates. Legacy grants, damaged grants,
maintenance and overlapping work still exclude conflicting submissions.

Reconciliation builds an append from fresh master. It rechecks the grants,
exact independent reviews, head CI and live refs. The committed queue alone
must match the full expected tree before merge. A changed base means a new
reconciliation. After merge, recheck the row and gates before each separate
signal and verify each tag at its reviewed pin. The workstation lock, release
priority, evidence and adoption gates are unchanged.

Seventeen focused tests pass. The fixture keeps an active release and grants
in two other clones, then verifies all three. Reversed append orders preserve
both entries. The failure cases include duplicate, changed, damaged, expired
and already consumed work. The substantive gate change requires independent
review before merge. Record the exact review with the integration.

Next, submit #3431, #3432, #3429, #3430 and #3437 under their own grants,
behind #3439. Each keeps its own attempt and evidence decision.
