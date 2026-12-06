# Balanced cooperative demonstration

Plans may declare `purpose` as `protocol-demo` or `diagnostic`; neither qualifies a production default.
The opt-in queue recipe `bench-cooperative-demo` executes the pinned JSON plan through
`bench/cooperative.py`. No new service, process preemption or execution lock is involved.
The waiter retains one exact-pin attempt and start receipt across invocations. Each batch
archives a digest-bearing bundle on the existing evidence branch before exit 75 permits
resumption. Only the last complete grid publishes the attempt's evidence receipt and end.

Since the lifecycle migration ([LIFECYCLE.md](LIFECYCLE.md)) the same runner also takes
schema-2 plans: an owning `investigation`, a cooperative `purpose`, exact `roles`, a per-batch
`batch_seconds` bound and either `commands` or a `measure` plan executed by
`bench/coop_measure.py`. `bench/receipt.sh start` records the plan's registration in
`started.json`. Every batch archives `target/<recipe>/<attempt stamp>-batch-NNNN` with
`completeness.json`: a partial bundle holds only its own batch, the final bundle the plan,
identity and every record. `bench/submit.sh` reads that file on every path (the runner or
`just submit-bundle`): partial publishes `receipts/<attempt>/batch-NNNN.json` only; final
publishes its last batch receipt and, once `cooperative.py --verify-bundle` accepts the grid,
`evidence.json` with `completeness`, `roles` and `registration`. A batch that runs past
`batch_seconds` is archived as partial evidence and ends the attempt (exit 3). The runner
refuses to measure when the evidence branch holds more archived batches than the local state;
`python3 bench/cooperative.py PLAN STATE PIN --recover ATTEMPT` then rebuilds the local
progress from those bundles, checked against their batch receipts' digests and the current
host regime, and the same attempt resumes at the next batch with its cumulative effort.

The frozen demonstration asks whether three batches of complete, correctness-checked
bzip2 round trips can resume without missing or duplicating measurements. Each batch has
one ABBA warmup and two measured ABBA rounds. Both arms execute the identical pinned
Python program; compression, decoding and process startup are charged together. Every
resume repeats the same 0.1-second settling and warmup, at the same host, CPU affinity,
kernel, interpreter and executable digests. The finite cumulative effort budget is 120
seconds (waiting for other recipes is excluded). Output digests must agree in every cell.
There is no timing acceptance band, early success, speedup claim or production decision.
These boundaries are complete balanced units for this diagnostic question; they do not
establish that a different thermal/cache-sensitive comparison can be divided safely.

`test_run_queue_multi.py` runs the representative experiment with local bare Git remotes,
real archives and receipts, and fake short jobs between batches. `test_cooperative.py`
checks incomplete-grid refusal, identity changes, corruption, missing batches, crashes,
publication failure and cumulative budget preservation. Nothing queues a physical run.
A physical pilot still needs the ordinary frozen/green registration and statistical review.

The plan, source pin and raw samples are immutable. Resume accepts only the next recorded
batch. Any interrupted measurement or lost publication leaves the attempt blocked; recover
its retained archive rather than removing markers or resetting the budget. Completed or
failed attempts are never automatically retried. Holds, removed rows and moved ready tags
are reconciled at each boundary. One waiting fresh recipe may run between resumed batch turns; pending long jobs rotate
and repository turns continue, so neither side depends on perfect duration estimates.

An independent final check is `python3 bench/cooperative.py --verify PLAN STATE PIN`: require every
registered batch, ABBA cell, digest, exact identity and cumulative effort. The archived
final bundle contains all records and the frozen plan. This verifier never produces an
adoption verdict. Release preflight's existing twelve balanced rounds and its full-grid
scorer are unchanged: their thermal/regime validity across interruptions is not established,
so preflight and recalibration stay atomic.
