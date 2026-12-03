claim: cooperative-rd-lifecycle
by: claude-code
outcome: partial
evidence: bench/test_cooperative_acceptance.py, bench/coop_measure.py (prepare), bench/test_coop_measure.py (Prepare), bench/cooperative/bench-coop-policy-paired.json, bench/cooperative/bench-coop-workers-knee.json, research/explorations/coop-policy-paired/, research/explorations/coop-workers-knee/, LIFECYCLE.md sections 7 and 9

**What was asked:** the migration's end-to-end acceptance: two legitimate investigations, a real decoder comparison yielding to another experiment, safe resumption including a runner restart, complete valid evidence recognised by exact-pin continuations, an evidence-informed variant and circulation through research conditions; then the physical demonstration.
**What I found:** the integrated pieces compose. The real runner, waiter, batch driver, submission and receipts on a scratch origin carry a comparison through a yield, a runner SIGKILL and a restart to final evidence that continuations, the frontier ledger and research conditions all read identically. One validity gap surfaced on the way to the physical run: nothing built the `ab` harness at the dispatched pin. A cooperative measure plan would therefore have measured whatever binary an earlier recipe left in `target/`, with the receipts naming this pin as candidate.
**What changed:**
- `bench/test_cooperative_acceptance.py` is the hermetic end-to-end acceptance. CI runs it in the submission job and on frontier-tool changes.
- `measure.prepare` is a registered, allowlisted `cargo build --release --example ab`. `cooperative.py` runs it before each batch is in flight. It is required for an unpinned `target/` harness.
- Two real demonstration recipes are frozen, each under its own explore investigation, with its question and decision rule recorded before data.
- A real local smoke ran actual `ab` through `cooperative.py`: two resumable batches, global rounds, a verified grid and recorded regime.
**What's next:** set both ready tags at the merged pin and add the two queue rows, comparison first. The workstation runner must be started from the current default branch to deploy the new scheduler, with a restart between the comparison's batches. Then read both through continuations, register the variant, and record the knee's finding.
**Caveats:** this is not the physical demonstration. No workstation run has happened under this claim. Whether the workstation runner is live, and which `run-queue.sh` it runs, is unknown from here.
**Incidents:** none
