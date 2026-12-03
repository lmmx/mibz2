# explore--coop-workers-knee

**Question (frozen 2026-12-03, before data):** at 10 and 20 threads on Wikidata, is `Plan::Workers`' advantage over the default policy a property of the worker plan itself, or of the thread count at which the default policy switches plans?

**Registration:** `bench/cooperative/bench-coop-workers-knee.json`. It is schema 2 with purpose `mechanism`, and its contents are:
- one balanced batch of 4 global rounds, with arms `mibz2-workers` and `mibz2` at 10 and 20 threads;
- `batch_seconds` and `budget_seconds` both 600, with an investigation ceiling of 1800 s;
- a harness built at the dispatched pin.

**Decision rule:** mechanism only, with no adoption consequence.
- A gap of the same sign at both thread counts points to the plan itself.
- A gap that changes sign or vanishes at the thread count where the default switches plans points to the switch.

Either reading is recorded here as a finding (`findings.tsv`), citing the attempt's receipts. The raw timings are not a finding.

**Role in the migration:** this is the shorter experiment of the acceptance demonstration (`bench/cooperative/LIFECYCLE.md` §9), and the comparison yields to it.

## Record (append-only)
- 2026-12-03: registered and frozen. Not yet run.
