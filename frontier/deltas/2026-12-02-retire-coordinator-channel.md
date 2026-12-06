claim: retire-coordinator-channel
by: claude-code
outcome: done
evidence: docs/notebook/2026-12-02-coordinator-removal-inventory.md; bench/receipt.sh; frontier/tools/workstation_receipts.py; tests/test_workstation_receipts.py; registration PR #2400; PR #2401

**What was asked:** issue #2393. Finish the coordinator removal: retire #145 as a message board, give workstation runs durable receipts any participant can read, reconcile #1065, and make the repository's behaviour match its architecture.
**What I found:** #145 was still the workstation's live channel. Every start, failure and evidence notice went there addressed `TO: coordinator`, and the last ones were posted at 22:30Z today. The channel-routing workflow and `coord.py`'s routing still ran. RULES, OWNERSHIP, PERFORMANCE-POLICY, STEWARDSHIP and RELEASING still gave the Coordinator operative duties, and #1065 had waited on Louis since 27 November. Two latent defects: the queue settings were read key by key with the checkout's copy first, so a checkout left at an old pin would have revived `# channel: 145`; and a pinned commit's own `submit.sh` posts wherever its own queue copy points.
**What changed:**
- Runs publish `started` (exact pin, ETA and overdue time from `expect=`), `evidence` and `ended` receipts on `evidence` under `receipts/<recipe>/<start>-<pin12>/`. Publishing is append-only, uses compare-and-swap pushes, and needs no `gh`.
- The waiter publishes receipts for any pin. A stand-in for `gh` turns an old pin's attempted #145 post into a digest-checked `evidence.json`. A manual `just submit` publishes its own receipts.
- `frontier.py workstation` and `brief` read the receipts.
- The routing workflow and routing commands are removed; `coord.py head-sha` is unchanged.
- The docs are migrated by meaning, and #1065 is adopted with its review's corrections under Louis's 2 December direction (decisions.md). `migrate-rules` is done.
- #145 is renamed and closed as an archive.
- The full inventory, the cutover, and what stays as a historical citation are in the notebook note.
**What's next:** #2253 needs master merged in. Its `workstation_runs` should read `workstation_receipts.py` instead of #145 notices, and its channel fallback should stay local. Details are in the notebook note. Louis only needs to update the workstation checkout for manual runs: the queue runner loads the new waiter from master on its next pass.
**Caveats:** no receipt exists until the first run after the merge. A waiter that started before the merge may post one last notice on the closed #145, where the comment still lands and the bundle is archived as usual. The overrun is observed from receipts by readers; the on-machine watcher and incident are #2253's.
**Incidents:** none persisted. I pushed one stray branch, `claim/register-retire-coordinator-channel`, outside this session's push scope. It holds only the claim-card commit, and the proxy refused its deletion.
**Utility:** 2 | removes the last central board and makes running or overdue workstation work visible in the brief.
