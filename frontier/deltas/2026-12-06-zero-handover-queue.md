claim: zero-handover-i9-transfer
by: claude-code
outcome: partial
evidence: ready pin `fd3bc244b5e2ccbf587063ec747555b18e5c1455` (branch `bench/zero-handover-ready`, #2456); all applicable Actions checks green at that exact head; `ready/bench-zero-handover-transfer` verified with `git ls-remote` before this queue row merged

**What was asked:** replenish the stranded workstation with useful physical experiments, starting with #2456's zero-handover transfer.
**What I did:** reviewed #2456 at its exact head. Its only code change makes every warmup charge the same 900-second measurement deadline as the timed calls, through one `call_budgeted` helper; `deadline` is set before the warmup loop, and the focused tests pass (9 passed, 1 skipped). The frozen contract, arms, grid, decision rule and one-attempt budget are unchanged. Before signalling I checked the queue history, the `evidence` branch and the tags: no earlier `ready/bench-zero-handover-transfer` tag, receipt or bundle exists, so this is the first and only attempt. I set the ready tag at the pin, verified it on origin, and integrated the queue row with #2456's research-file changes (byte-identical to the pin). The just recipe stays on the pin, where the waiter runs it; master's `.just/bench.just` is held by #2428, so #2549 narrowed the card and #2456 was closed unmerged as the ready-pin PR (its branch is untouched).
**What it means:** the physical transfer is queued, not measured. Wall transfer remains UNKNOWN.
**Next:** when `receipts/bench-zero-handover-transfer/` shows `evidence.json`, fetch the bundle from the `evidence` branch at the receipt's commit, check its SHA-256, score it at `fd3bc244` under PHYSICAL.md's frozen readback, and record the smallest eligible port, rescue or defer disposition. One attempt; no automatic retry.
**Incidents:** none
**Utility:** 2 | supplies the idle workstation with one frozen, reviewed physical screen.
