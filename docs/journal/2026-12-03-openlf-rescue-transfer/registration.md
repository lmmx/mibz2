# OpenLF rescue: prospective physical transfer screen

Claim: `openlf-rescue-i9-transfer`. This is a C1a / PERFORMANCE-POLICY §2c diagnostic,
not production acceptance. Preserve #2422 REGRESSES and every #2442 VM finding.
No physical observations preceded this registration.

## Question and paid contract

Does #2442 `M2_lf_w8inl_dual2inl` remove the measured V4 obstruction and establish
useful physical wall performance against the dense-anchor control and shipped reader?
The source and transitive local dependency trees are frozen in
`bench/openlf-rescue-transfer/physical-source-pins.json`; the ready commit freezes
this registration, driver and scorer together. Rust 1.99.1, the shipped release
profile (optimization level 3, one codegen unit, fat LTO, line-table debug info),
no `target-cpu=native` or JCC override. Do not replace a source after data.

Five arms: shipped BzReader; #2442 `C2_v2_dual2inl` (`dense`);
`V4_orig_openlf` twice (`v4-a`, `v4-b`, A/A validity); and
`M2_lf_w8inl_dual2inl` (`rescue`). All arms deliver the complete ordered bytes into
a Vec, with CRC validation, stream discovery, worker setup, construction, fallback,
output allocation/copying and teardown inside elapsed wall time. Compressed input
loading and independent libbzip2 hashing are outside timing. Each sample is a fresh
process; repetitions reuse the final output Vec equally in all arms. RSS is that
process's `/proc/self/status` VmHWM, including input and delivered output.

Budgets are 1/4/8/10/12 total requested threads. At 1, all paths are sequential.
At larger budgets, each research barrier pool receives `budget - 1` workers,
reserving the calling/discovery/output thread. The shipped reader receives
`budget - 3` in its public parallel argument, reserving its feeder, scanner and
calling/output threads; its public argument is not itself a total-thread cap.
Record requested worker limits, effective block workers and constructed total
threads; reject any plan exceeding the registered budget. Record shipped block workers via
`parallel_decoder().threads()` and research configured worker limits. Research
pools may spawn fewer workers for small batches. Do not equate a worker limit with
observed simultaneous runnable threads. This is the #2442 paid barrier comparison;
it does not substitute #2391's different overlapping pool or claim parity with its
historical worker-parameterized timing grid.

## Frozen panel and budget

Primary inputs: pinned Wikidata x4 and scale-4 text, every total budget above.
Secondary inputs: scale-4 records/random/runs/pattern/onebyte at 1 and 8.
`bench/forward_adopt.py::prepare_inputs` materializes and records hashes and lengths;
its source and the root corpus generator are pinned. Full-output SHA-256 and length
against Python libbzip2 for every arm/cell precede timing. Existing #2442 malformed
error tests plus adapter malformed/truncated and multistream parity tests are
prerequisites. No new unsafe code.

Nine rounds per cell; rotate all five arms by round; two seconds settle before
each round. A premeasurement decode per arm chooses one common repetition count
`min(64, max(1, ceil(0.2 / fastest_wall)))` for that cell, keeping short guards
measurable. This formula is frozen. No dropped samples or selective reruns.
Measurement ceiling 1,200 seconds, individual child ceiling 120 seconds; one
physical attempt, no automatic rerun. The complete recipe, including setup, parity and build, has a 2,400-second ceiling. Planned wall duration 15–25 minutes including preparation; a hung
build/parity or measurement abort preserves an incomplete bundle and grants no pass.

## Validity and immutable decisions

Require an unvirtualized physical i9-10900K, 10 cores / 20 CPUs with all 20 allowed,
explicit unlimited CPU quota, clean exact ready checkout, registered toolchain,
and source-tree pins. Missing telemetry is unknown. Require all 900 timed rows,
100 parity receipts, finite positive wall/RSS, matching paired output/repetitions,
fixed plans, and all A/A paired median ratios within [0.97, 1.03]. Any failed
prerequisite or incomplete/duplicate grid makes the attempt VOID. Keep every row.

Use the existing deterministic paired bootstrap (`bench/mtf_fold.py`) for median
wall ratios and 95% intervals. This budget-normalized comparison does not reproduce the historical public-argument
scaling grid or imply a production dispatch threshold. Report each rescue contrast against V4-a, dense and
ship, all primary and guard cells and their absolute median wall and RSS ratio.
For each contrast, REGRESSES if any primary lower CI exceeds 1; otherwise GAIN if
any primary upper CI is below 1; otherwise INCONCLUSIVE. Overall REGRESSES if any
contrast regresses; TRANSFERS only when all three are GAIN without primary harm;
otherwise INCONCLUSIVE. Keep per-cell gains and harms even when the headline is
negative, including possible high-concurrency opportunities despite a 1T cost.

Every guard median loss above 5% and RSS growth above 10% is explicitly flagged for
trade-off assessment, not hidden by the headline. A diagnostic TRANSFERS permits
only the smallest bounded port assessment under ordinary correctness, B5 where
applicable, §1–2, C6 and release gates. Other results direct a scoped repair/defer
assessment. This diagnostic cannot waive primary no-loss or adopt production code.

Run: `bash bench/openlf-rescue-transfer/run.sh` through an ordinarily reviewed,
green `just submit` recipe once queue ownership is legitimately acquired. No run
is authorized merely by preparing this branch. Readback uses `screen.py DIR --score`
at the exact ready pin after verifying the archived bundle SHA-256. Smoke runs
are always labelled SMOKE-NOT-EVIDENCE and do not spend a physical attempt.
