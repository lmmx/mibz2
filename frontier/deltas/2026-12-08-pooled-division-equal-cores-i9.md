claim: pooled-division-equal-cores-i9
by: claude-code
outcome: partial
evidence: receipts/bench-pooled-division-i9/20261207T021258Z-b42499532d50/ (batch-0000 bundle sha256 f86fa715, evidence cb94c459); run pin bench/pooled-division-i9-r2 at 8454a44b; registration ee572436f7caf2fd

**What was asked:** recover or re-queue the pooled-division i9 run that the brief listed as recovery-required, so the i9 queue has runnable supply again.
**What I found:** the attempt did not fail on the machine or the decoder. `verify_grid` in `bench/coop_measure.py` demanded one output hash across the whole grid, and this is the first `measure` plan with more than one corpus (five). Replaying the archived batch-0 record through the pin's verifier raises `output hashes differ: 5 distinct`; each file has exactly one hash across every arm, thread count and round. Batch 1 measured, then `publish_batch` raised in `verify` before tarring, so the attempt ended exit 1 and batch 1 exists only in the workstation's local state. The fixture's fake `ab` gave every file the same hash, which hid it.
**What changed:** `verify_grid` checks one hash per registered file, with a test that fails on the old code. Attempt 2 is a budget-only re-registration (`batch_seconds` 1100, `budget_seconds` 2200) recorded in research/pooled-division/README.md; question, arms, corpora, grid and frozen rule are unchanged. It runs at `bench/pooled-division-i9-r2` (b4249953 + the fix + the re-registration; the plan's src/Cargo/ab dispatch condition holds). The queue row points at that branch; the ready tag moves to its head once CI is green.
**What's next:** read the attempt-2 bundle back against the frozen rule (PASS/STOP/RESCUE/INCONCLUSIVE) and record it here and in the claim. The pre-registered evidence-informed variant no longer fits the 3600 s ceiling.
**Caveats:** attempt 1's batch 0 stays partial evidence and is not pooled into attempt 2. I read its per-cell medians before re-registering; nothing changed bears on the decision rule. Attempt 1 stays recovery-required in the receipts (its `ended.json` outranks any suspension receipt); its local batch 1 could still be published from the workstation, but nothing waits on it.
**Incidents:** none
**Utility:** 2 | unblocks the only i9 measurement of the equal-core pool and every future multi-corpus cooperative plan.
