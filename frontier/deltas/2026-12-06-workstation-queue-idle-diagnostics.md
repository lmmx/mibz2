claim: workstation-queue-idle-diagnostics
by: claude-code
outcome: done
evidence: #2548; bench/run-queue.sh; bench/test_run_queue_multi.py (IdleDiagnostics, 5 fixtures); frontier/OPERATIONS.md

**What was asked:** find what repeats "the queue is doing nothing" and make the runner's idle output say what each entry is doing.

**What I found:** the repeat is `bench/run-queue.sh` under `--wait`. Since #2466 it refreshes every 60 s, and each refresh's `new_entries` (run in a command substitution, so it cannot remember) wrote one "attempted ... never retry" line per terminal entry, and an unreadable origin wrote git's fatal lines plus "left out of this pass", every minute, with no line saying the runner was idle or why. A day's wait with ten settled entries is about 14,000 identical lines.

**What changed:** `new_entries` now writes each entry's state to a file the parent reads; `note_states` reports an entry when first seen terminal and whenever it changes. Remote attempts are classified from their receipts (latest attempt per exact pin, any evidence settling it): completed with evidence, failed with its exit, ended 0 without an evidence receipt, or unended; a local `ran/` marker without a receipt is reported as unpublished local work. An unreadable origin is reported once per reason (git's first error line included) and on recovery. One `idle, nothing runnable:` count line per repository appears when the picture changes or every `RUN_QUEUE_HEARTBEAT` s (default 1800). Receipts are reread only when the evidence branch's commit moves.

**Unchanged:** which entries run, exact-pin skipping (attempted pins are never retried, whatever they report), the machine lock, the 60 s refresh, cooperative boundaries, housing and isolation. No host configuration.

**Checks:** five frozen fixtures fail on master's runner and pass here; all 34 runner tests, `test_workstation_queue`, `test_submit`, `test_cooperative_acceptance` pass.

**Deployment:** a running copied runner keeps its old copy; the owner's next ordinary `just workstation-queue` start picks this up. No owner action otherwise.
