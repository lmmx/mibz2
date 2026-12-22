# The cooperative experimental lifecycle: implementation contract

Owner direction, 3 December 2026: migrate the workstation from "one experiment starts once, runs
uninterrupted and finishes once" to one lifecycle in which an experiment may be divisible,
resumable and intermediate to a continuing investigation. Source: the five assessments in
[the cooperative queue journal](../../docs/journal/2026-12-03-cooperative-queue-frontier-integration.md)
and the [physical R&D cadence journal](../../docs/journal/2026-12-03-physical-rd-workstation-cadence.md).
This is the shared contract the four work packages implement. It reuses the runner, receipts,
continuations and frontier; it adds no service, scheduler, queue, lock, role or coordinator.
The executable statement of the shared semantics is
[`frontier/tools/experiment_lifecycle.py`](../../frontier/tools/experiment_lifecycle.py) and its
tests ([`tests/test_experiment_lifecycle.py`](../../tests/test_experiment_lifecycle.py)); every
consumer calls it rather than re-deriving a state.

## 1. Identities

| identity | form | meaning |
|---|---|---|
| investigation | a claim id, or `PROGRAMME--SLUG` (an investigation lease); parts never contain `--` | the continuing question and its cumulative budget |
| experiment | `<recipe>@<pin>#<registration sha256, 16 hex>` | one frozen comparison: plan, roles, inputs, grid, budget |
| attempt | `<recipe>/<UTC start>-<pin12>` (unchanged) | one authorised execution of the experiment |
| batch | `<attempt>/batch-NNNN` | one independently valid balanced unit of the attempt |

A ready tag is a mutable publication signal for an experiment's pin; it is not the experiment.
A continuation key is `<investigation>--<action>`; its claim is the text before the last `--`
(`continuation.split_key`), so `PROGRAMME--SLUG--readback` keys round-trip and one-`--` keys are
unchanged; `hold-free:PROGRAMME--SLUG` waits on the investigation lease.
Exact-pin once semantics are per attempt, not per batch: a cooperative attempt has one
`started.json`, any number of `batch-NNNN.json`, and at most one `evidence.json`/`ended.json`.

## 2. Immutable registration

A cooperative recipe is `bench/cooperative/<recipe>.json` at the ready pin plus its queue row.
Schema 1 (the historical `bench-cooperative-demo`) stays valid and unchanged. New plans are
schema 2 and add, frozen before any batch (`validate_registration`):

- `investigation`: the owning investigation id; `purpose`: one of `mechanism`,
  `comparative-development`, `transfer-confirmation` (cooperative), or
  `adoption-qualification`/`release-validation` (atomic only, refused here);
- `roles`: `{candidate, baseline?, reference?, recovery_base?}` exact 40-hex pins;
- `batch_seconds`: the registered bound on one uninterrupted batch (at most 1800), alongside the
  cumulative `budget_seconds`; optional `investigation_budget_seconds` (constant across the
  investigation's experiments);
- either schema-1 `commands`/`stdout_sha256`, `measure` (§7) for real decoder comparisons, or
  `kernel_bench` (`bench/coop_kernel_bench.py`) for standing copied-kernel variant screens
  (frozen `question` + `decision_rule`, `default` + `jcc32` builds, 233 Open Wikidata exactness,
  paired medians vs verbatim copy, per-variant hardware counters).

The registration digest is sha256 of the canonical (key-sorted) JSON. Any change is a new
experiment. Because the digest ignores object key order, any order that matters to execution or
verification (arms, corpora, threads) is registered as a list; persisted copies of the plan
keep the registered key order but no reader may depend on it.

## 3. Execution authority

Unchanged checks bind every ready signal: reviewed exact head, exact-head CI, live lease of the
requesting session, no open flag, no hold, the row on the default branch, finite budget. New:
an investigation lease (`hold/PROGRAMME--SLUG`) may request its own cooperative recipe without
a separate run claim when the plan at the reviewed head declares that `investigation` and the
remaining investigation budget (`investigation_spend` over receipts) covers `budget_seconds`.
Run-request CI uses `ci_checks.effective_status` (the #2426 equivalence), not a second
definition of green. Release preflight and recalibration remain atomic and claim-authorised.

**Completion row** (claim `admission-completion-deadlock`; owner direction 13 December 2026:
admission control regulates the creation of new obligations, not the completion of existing
ones). The same investigation lease, original or re-acquired after its producer departed, may
reserve one append to `bench/workstation-queue.txt` by recipe: `claim PROGRAMME
--investigation SLUG ... --queue-row RECIPE --pin SHA --pr N --review ID`, or `renew ID
--session S --queue-row ...` for a live lease. Acquisition verifies, from origin, that the
recipe is registered for that investigation (a plan here declaring it, which the plan at `SHA`
must also declare, or the one waiting run card on master whose question names it, whose frozen
40-hex pins must include `SHA`), that the review is at the exact head `SHA` of PR `N` with none
requesting changes, that it is independent (a `Verdict: FIT TO ...` line and a `Reviewer
instance: <16 hex>` line, from `frontier.py instance`, naming no instance recorded on the
investigation's hold history; the producer's self-review is ineligible), that no
`run-receipt/RECIPE/SHA` tombstone exists, that master's queue neither lists the recipe nor
has a row for the investigation, and that the recipe never had a row in master's queue history
(a run set ready through the standing route leaves no receipt tag; queueing it again is a repeat,
an ordinary new obligation). Since 15 December 2026, the admission epoch protects a logical
`bench/workstation-queue.rows/RECIPE` key. Distinct reviewed appends can coexist with each
other and a versioned release. Existing broad maintenance locks, flags, legacy whole-file
grants, the same investigation or recipe and release recipes remain exclusive. No row file
is executed or written. Follow [reconciliation](../../frontier/OPERATIONS.md#concurrent-workstation-submissions)
for the queue-only PR. The lease records `queue_row`, `queue_pin`,
`queue_pr`, `queue_review`, `queue_registration` and `queue_granted_at`. The grant ends six hours
after `queue_granted_at`: no renewal, and no repeated `--queue-row` for the same row, extends the
lease past that bound. A plain renewal once master's queue lists the row drops the row key and
every `queue_*` field, so the investigation continues as an ordinary lease. If the row has not
landed by the bound, the whole lease lapses there and its recipe key is free; continuing needs a
fresh acquisition through `claim PROGRAMME --investigation SLUG`, with every check above made
again (each grant is bounded; a fresh one starts its own six hours).
No claim is opened and `max_open_claims` is not read; quiet/drain, flags, the live-hold budget
and every check of the ready signal itself are unchanged. `frontier.py workstation` lists such a
waiting card as a completion (eligible, held or blocked), not as an admission.

## 4. Lifecycle transitions and receipts

Receipts stay append-only under `receipts/<attempt>/` on `evidence` (`bench/receipt.sh` accepts
`batch-NNNN` and `suspended`). `started.json` of a cooperative attempt adds `cooperative: true`,
`registration`, `investigation`, `purpose`, `roles`, `batches`, `batch_seconds`, `budget_seconds`;
`receipt.sh start` derives them itself from `bench/cooperative/<recipe>.json` at the checkout (the
ready pin), so no caller passes them. `batch-NNNN.json` carries `index`, `registration`,
`completeness`, `effort_seconds`, `active_started_at`/`active_ended_at`, `occupancy_seconds`,
`overran`, and the archived `run`, `bundle`, `sha256` and `evidence_commit`
(`workstation_receipts.py` classifies cooperative attempts through `interpret`).

```text
(ready, not attempted) -> running -> [batch k archived] -> yielded -> running -> ... -> complete
                              |                              |\-> suspended (held/removed/moved) -> yielded (same pin only)
                              |                              |\-> superseded (successor or abandoned; terminal, history kept)
                              \-> recovery-required (ended without final evidence; recover, never rerun)
```

`interpret(events, now, attempt, later_start)` returns exactly one of `running`, `overdue`,
`unended`, `yielded`, `stalled`, `complete`, `recovery-required`, `suspended`, `superseded`,
`malformed`. A later start supersedes only an *atomic* unended attempt. Suspension and
supersession are explicit `suspended.json` receipts with a `reason` (`held`, `removed`, `moved`
are resumable suspensions; `superseded`, `abandoned` are terminal) published by the runner at
the boundary where it observes them, or by the investigation owner. A batch that exceeds
`batch_seconds` is not interrupted. If another entry was waiting for the machine (or that
cannot be told), it is archived with `overran: true` and the attempt ends (its cooperative label
was false); its data stay partial evidence for a redesigned experiment. If nothing was waiting,
it counts as a complete batch, with the excess recorded in its `allowance`
([OPERATIONS.md](../../frontier/OPERATIONS.md), "A batch past its allowance with nothing waiting").

## 5. Partial versus final evidence

Completeness is intrinsic to the bundle, not to how it is submitted. Every cooperative bundle
carries `completeness.json` (`completeness_record`): `partial` for batches 0..n-2, `final` for
the last. `submit.sh` publishes `batch-NNNN.json` (never `evidence.json`) for a partial bundle,
whichever path submits it, and `evidence.json` with `completeness: "final"`, `roles` and
`registration` only for a final bundle whose grid verifies. Partial bundles hold only their own
batch record (no quadratic re-archiving); the final bundle holds the plan, identity, every
batch record and their digests. Bundles archive under `<recipe>/<attempt stamp>-batch-NNNN`.
Legacy archive discovery remains a historical fallback and excludes any bundle whose
`completeness.json` is partial and anything under `cooperative/`.

Evidence matching is role-aware (`evidence_matches`, `role_pins`, `bundle_roles`): receipt
`roles` first; historical receipts only identify their dispatched pin as candidate; an
unlabelled or baseline SHA never satisfies a candidate dependency. A plan cannot name the
commit it is frozen in, so the dispatched ready pin also speaks as candidate unless that SHA is
registered in another role. `evidence_state(attempts, recipe, pin, now)` is the one receipts-first
reading of `evidence:<recipe>@<pin>`: complete (final evidence) -> ready; running, yielded,
stalled or suspended -> waiting; recovery-required -> failed; malformed -> unknown; no receipt
naming the pin -> historical archive fallback, never a partial bundle or `cooperative/`.
Bundle members besides the records: `completeness.json`, `batch_receipt.json` (the batch
receipt's own fields) and, in the final bundle, `roles.json`; `commits.txt` labels the
dispatched pin `head` and each other registered role by name.

## 6. Recovery, clocks and budgets

- Recovery: a retained bundle is resubmitted (`just submit-bundle`) and keeps its completeness.
  Lost local progress is reconstructed from archived batch bundles verified against their
  `batch-NNNN.json` digests, without repeating a batch or resetting the budget, only when the
  recorded host regime and registration re-establish exactly; otherwise the attempt stays
  `recovery-required`. A failed final *publication* later recovered by resubmitting the retained
  final bundle reads `complete` (same registration, final last batch, no overrun); its nonzero
  `ended.json` stays as history. `cooperative.py PLAN STATE PIN --recover ATTEMPT` does this and writes the
  runner's `resumable`/`receipt` markers; `cooperative.py` refuses to measure while the evidence
  branch holds more archived batches of the attempt than its local state (or cannot be read).
- Clocks (`clocks`): queue delay (ready to first start), active execution (sum of batch active
  windows), yielded waiting (gaps between batches), feedback latency (ready to final evidence).
  Overrun applies to active execution against `batch_seconds`; a long yielded wait is `stalled`,
  a scheduling observation, never an overrun.
- Budgets: per-batch `batch_seconds`, per-experiment `budget_seconds` (measurement effort,
  enforced by `cooperative.py`), per-investigation spend (`investigation_spend` over all its
  attempts, checked at registration). Occupancy (bundling, publication, refresh) is recorded
  separately in each batch receipt (`occupancy_seconds`) and is not charged to measurement.
- Scheduling (`run-queue.sh`): a fresh experiment's first turn is *admission* and consumes the
  fresh allowance whether it completes or yields; only a turn of an already-pending attempt
  restores it, so fresh cooperative arrivals cannot starve pending work (A1 B1 A2 C1 B2 ...).
  At a boundary with pending work the fresh choice is the shortest estimate (a cooperative plan's
  `batch_seconds` at the ready pin, else the queue line's `expect=`; unknown is long), except
  that an entry passed over `RUN_QUEUE_MAX_PASSOVER` (default 3) times goes first. With nothing
  pending, queue order is unchanged. On start the runner rebuilds pending attempts from
  `ran/*/resumable` markers, oldest yield first. A pending pin whose row was removed, whose
  `hold/` tag appeared or whose ready tag moved publishes `suspended.json` (reason `removed`,
  `held` or `moved`) once and stops being pending; it resumes only at the same pin.

- Frontier reading (`frontier.py`, `bench/run_requests.py`): queue supply and `pin_has_evidence`
  read receipts first through `evidence_state` and fall back to final archives only (a partial
  bundle or a SHA recorded only as `base`/`baseline`/`reference` never counts). A pin whose newest
  attempt is `recovery-required`, `superseded` or `malformed` is *consumed*: listed apart, neither
  supply nor occupied capacity. Replenishment: nothing runnable is the existing pressure; only
  started cooperative attempts pending attracts at most one short experiment; fresh supply beside
  them, or an atomic pending run, attracts none; unknown attracts none. A run request may name an
  investigation `PROGRAMME--SLUG` holding its own lease when the plan at the reviewed head
  registers that investigation and its budget fits the investigation's receipt-charged spend.
  A returned result names its registered purpose and investigation; only transfer confirmation
  (or an unregistered historical run) points to C6 adoption. Findings rows citing
  `receipts/<attempt>/` circulate in research conditions with that provenance; a batch receipt
  alone stays partial, and receipts are never turned into findings automatically.

## 7. Scientific measurement interface (for `measure` plans)

A readback summary of a result on Wikidata x4 gives both throughputs: the recycled-buffer path
(`par_fused`, 8.29 GB/s with the worker stack) and the fresh-buffer `decode_parallel` path
(0.5.33: 5.77 GB/s). The fresh-buffer path is bounded by page provisioning (#3709, #3628) and
is not changed by `par_fused`.

`bench/coop_measure.py` exposes `measure_batch(plan, index, remaining_seconds) -> dict` with
`samples` (each `{round, position, arm, threads, file, wall, cpu, rss_kb, hash}` using
*global* round ids `index * rounds_per_batch + r` and the registered arm order) and `machine`
(regime facts), and `verify_grid(plan, batch_records)` which raises unless every registered
(round, arm, threads, file) cell appears exactly once, in the registered global order, with one
output hash, and each batch's regime is comparable to batch 0 under the plan's registered
`regime` rules. `examples/ab.rs run` gains `--round-start N`, so a resumed batch continues the
global rotate-and-reverse order. `cooperative.py` calls these when `measure` is present and
keeps its schema-1 `commands` runner otherwise.

The `measure` object (`validate_measure`, documented in the module): `ab` (default
`target/release/examples/ab`), `arms` (ARM or ARM@EXE, registered order), `threads`, `files`
(`{path: sha256}`, distinct stems), optional `builds` (`{path: sha256}`; an unpinned
executable's digest is recorded per batch and must not change), `args` (only the allowlisted
`ab run` flags; `--arms/--threads/--rounds/--round-start` are derived), optional `settle`,
`telemetry` and `regime.equal` (dotted keys of the batch's `machine`, which always fixes host,
kernel, executables and corpora). Each batch runs the plan's `warmups` rounds (discarded, at
rounds from 0, identical on every resume) and then its `rounds_per_batch` global rounds;
`measure_batch` raises `MeasureError` and never retries. A harness under `target/` that the plan
does not pin by digest must register `prepare` (`cargo build --release --example ab`, optionally
`--locked` or `--features F`). `cooperative.py` runs it in the dispatched checkout before every
batch, ahead of the batch being in flight, so a binary another recipe left there is never measured
as this pin. The build is forced into `./target` (`--target-dir target`, with `CARGO_TARGET_DIR`
and `CARGO_BUILD_TARGET_DIR` removed), and cargo's own artifact record for `ab` must name
`measure.ab`, or the step refuses. A failed or timed-out build leaves the batch resumable, at batch
0 as at any later batch, with nothing measured. The build's time is not charged to the batch or the
budget. Cargo rebuilds nothing unchanged on resume; a changed digest across batches is caught by
`verify_grid` at the end, not per batch. `verify_grid` returns the ordered
samples for the existing paired-ratio scoring; it gives no verdict. Prepared plans that are not
yet recipes live under `bench/cooperative/plans/` (validated by `bench/test_coop_measure.py`);
`make_fake_ab` there is the stand-in harness for `cooperative.py`'s hook fixture.

## 7a. Housed execution (optional)

Under the owner's Podman housing ([bench/podman/README.md](../podman/README.md)) the driver that
runs is the trusted default-branch snapshot, on the host, with `WORKSTATION_HOUSING_STAGING`
set, in the exact-pin clone's read-only working tree (read only as data); its git operations and
submission run in the workstation checkout, which is never checked out at the pin. Only `prepare_batch`, `measure_batch` (or the registered commands) and the identity facts
(affinity, executable digests) run inside the container, through `bench/podman/coop_inner.py`,
which uses the pin's `bench/coop_measure.py` as the measurement procedure exactly as a native run
would. Every state transition of §4-§6 (batch records, `inflight`, `resumable`, `complete`,
bundles, receipts, recovery) is the host driver's and is unchanged. The identity gains a
`housing` object (backend, image id, memory and swap bytes, PID limit, mount targets and modes),
so a resumed or recovered attempt under another regime is refused (§6), and every housed bundle
carries `housing.json`. The runner commit is recorded per batch but is not identity: the default
branch may advance between batches.

## 8. Work packages (claims), owned paths and interfaces

| claim | owns | provides | consumes |
|---|---|---|---|
| [coop-lifecycle-evidence](../../frontier/claims/coop-lifecycle-evidence.toml) | `bench/cooperative.py`, `bench/test_cooperative.py`, `bench/cooperative/*.json`, `bench/cooperative/README.md`, `bench/receipt.sh`, `bench/submit.sh`, `bench/test_submit.py`, `frontier/tools/experiment_lifecycle.py`, `frontier/tools/workstation_receipts.py`, `frontier/tools/continuation.py`, their `tests/` | §1, §4-§6: receipts, completeness, submission, recovery, continuation keys and evidence probe | `coop_measure` (§7) |
| [coop-responsive-scheduling](../../frontier/claims/coop-responsive-scheduling.toml) | `bench/run-queue.sh`, `bench/await-submit.sh`, `bench/test_run_queue_multi.py`, `bench/test_workstation_queue.py` | fair selection, short-job preference, restart reconstruction, boundary suspension | `receipt.sh` events, `interpret` |
| [coop-scientific-execution](../../frontier/claims/coop-scientific-execution.toml) | `bench/coop_measure.py`, `bench/test_coop_measure.py`, `bench/cooperative/plans/`, `examples/ab.rs` (round-start only), `.github/workflows/test.yml`, `bench.yml`, `bench-links.yml`, `.github/ci_scope.py` (cooperative coverage) | §7, CI coverage | `cooperative.py` hook |
| [coop-frontier-integration](../../frontier/claims/coop-frontier-integration.toml) | `frontier/tools/frontier.py`, `tests/test_frontier.py`, `bench/run_requests.py`, `bench/test_run_requests.py`, `frontier/tools/research_conditions.py`, `frontier/README.md`, `frontier/OPERATIONS.md`, `frontier/CAPABILITIES.md`, `frontier/CONTINUATIONS.md` | §3, receipts-first readiness, cooperative-aware replenishment, purpose-aware disposition, returned-evidence attraction | `interpret`, `evidence_matches`, `investigation_spend`, `disposition` |

The parent [cooperative-rd-lifecycle](../../frontier/claims/cooperative-rd-lifecycle.toml) owns
this contract and the end-to-end acceptance. The existing `max_open_claims` ceiling admits two
packages now: lifecycle/evidence and scientific execution (the critical path) are `open`;
scheduling, frontier integration and the acceptance stay `idea` and are admitted in the ordinary
way as slots free (any participant, within the ceiling). The ceiling is not raised. Interfaces change only by amending this file and
the shared module in the owning package's PR, with the other packages' tests still passing.
`bench/workstation-queue.txt` keeps its ordinary queue ownership, apart from one investigation's
time-bounded completion row (§3). #2253 overlaps the runner and
frontier paths; reuse its applicable pieces selectively, it is not a prerequisite.

## 9. Acceptance

Hermetic regressions in each package exercise the source-derived counterexamples: premature
completion from a partial bundle, baseline/candidate identity confusion, starvation under
continuing fresh *cooperative* arrivals and across a runner restart, publication recovery of
partial and final bundles, budget preservation across resumption and across experiments of
one investigation, and the investigation-id continuation key. The migration is complete only
with the journal's end-to-end demonstration on the authorised workstation after ordinary
deployment: two investigations, a real decoder comparison yielding to a shorter experiment and
resuming across a runner restart, complete valid evidence recognised by exact-pin
continuations, a subsequent evidence-informed variant, and the other result circulating
through research conditions. Hermetic tests, merged code or queued experiments are not that
demonstration.

The hermetic acceptance is `bench/test_cooperative_acceptance.py`. It runs the real runner,
waiter, batch driver, bundling, submission and receipts against a scratch origin, with only the
measurement a fixture. The comparison archives a batch and yields to the shorter experiment, the
runner is SIGKILLed during the shorter experiment's batch, which is still between the
comparison's batches, and a new runner rebuilds and finishes the same attempt. Continuations then
read final evidence for both exact pins without archive discovery, and partial progress was never
ready. Budgets are charged once per batch, purposes decide the dispositions, a variant within the
remaining ceiling is registered (by a direct `ready/` tag, so `run_requests.py`'s admission check
is covered by its own tests, not here) and run, and a receipt-cited finding circulates.

The physical demonstration uses `bench/cooperative/bench-coop-policy-paired.json` (investigation
`explore--coop-policy-paired`) and `bench-coop-workers-knee.json` (`explore--coop-workers-knee`).
Their questions and decision rules are in `research/explorations/<slug>/README.md`. Its remaining
steps:
1. Set `ready/<recipe>` for both at the merged pin (`run-signal.yml`, standing authorisation),
   then add the two queue rows, comparison first. Each recipe's `roles.candidate` names the
   decoder source; dispatch only where `git diff --quiet <candidate> <pin> -- src Cargo.toml
   Cargo.lock` holds.
2. Run them on a runner started from origin's default branch, so that #2471's scheduler is
   deployed. A runner restart between the comparison's batches is part of the demonstration.
3. Read both through `evidence:<recipe>@<pin>` continuations.
4. Register the comparison's evidence-informed variant within its 4800 s ceiling.
5. Record the knee's finding in its `findings.tsv`, citing the receipts.

**Performed 3 December 2026.** Both recipes ran at 2fceb669 on the owner's runner. The comparison
archived batch 0, yielded to the knee and was resumed by a restarted runner for batches 1 to 3.
Both were read through their exact-pin continuations and accepted by `verify_grid`. The
comparison's frozen rule chose `bench-coop-policy-smt`, which the live runner took at 2d6c5edf
and returned complete. The knee's finding circulates through `findings.tsv`. The readings and
receipts are in `research/explorations/coop-policy-paired/` and `coop-workers-knee/`, and the
delta is `frontier/deltas/2026-12-03-cooperative-rd-demonstration.md`. The migration is complete.
