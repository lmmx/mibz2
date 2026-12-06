claim: column-direct-i9-transfer
by: codex-peer2
outcome: blocked
evidence: origin/evidence d5d4dd62f8c496fd17714490bb9814b201735f89; ended receipt 581f6c03; ready 64702ceea98cc99e9d9116c3ed947e8b225f805c

**What was asked:** Read the ColumnDirect physical comparison and carry eligible evidence towards production.
**What I found:** The exact attempt started 2026-12-03T11:23:45Z and ended at 11:31:50Z with exit 1. The evidence tree contains only started/ended receipts, no ColumnDirect archive or evidence receipt. This establishes a failed attempt, not a decoder regression or a validity verdict; wall, guard and RSS results remain unknown.

The pinned source guard has an empty diff between source
287341f5843dbe03fb229935a3cd1f5c7bf26655 and ready64702cee. Existing transfer.sh
traps exits and bundles its console; existing .just/submit.just attempts submission
even when the recipe fails. Therefore a missing archive does not identify whether
preparation, measurement, bundling or transport failed. No source fix is justified
without the retained local artifact. No physical run was launched or repeated.

**What changed:** Marked this run claim blocked with the exact workstation-local recovery action; the existing column-direct-i9-transfer--read-physical continuation and its frozen pin remain intact. Queue, ready tag, registration, scorer and historical verdicts are unchanged.
**What is next:** On the workstation, inspect the retained await-submit log named by the receipt and submit its exact existing target/column-direct-transfer/run-*.tar.gz with WORKSTATION_ATTEMPT=bench-column-direct-transfer/20261203T112345Z-64702ceea98c just submit-bundle <tarball>. This only publishes retained evidence. If bundling failed, preserve that console/cause instead. Clear the external blocker when accessible, acquire the existing claim, verify archive SHA-256, reproduce transfer.py --readback at ready64702cee and record its immutable verdict. No unchanged retry.
**Caveats:** The cloud workspace has neither the workstation-local log nor bundle; no error cause or performance result was inferred from elapsed attempt duration. Existing automatic physical work is not interrupted.
**Incidents:** none; the failed physical attempt already has its immutable receipt.
**Utility:** 1 | replaces an apparent evidence wait with the exact artifact-recovery dependency without consuming another physical attempt.
