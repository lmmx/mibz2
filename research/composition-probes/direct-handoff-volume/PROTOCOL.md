# What the direct pool pays between blocks

Investigation `decoder-composition--direct-handoff-volume`, 26 December 2026.
One investigation, `direct-post-ranks-plan-finish-traffic`. Base
`935239c7f9eabd1a01b87fd8a29988d78bde0fb6` has the same src tree
(`6306f2d4f49c56b540d44ba3941cb8d86e0243a3`), manifest, lock and toolchain
as release d89d109f (0.5.38). The question is how much time lies outside
block decoding and which work at discovery, dispatch or handoff can be
removed from the fresh, contiguous output call. No API or default changes.

## Boundaries and stopping rule

The objective is `decode_parallel` returning 838,800,784 verified bytes on the
i9-10900K, Wikidata ×4, ten threads, unrestricted placement. The timer stops
at return, before the harness reads or frees the vector. The reference is
about 126 ms. The target is 83.8800784 ms. Distinct blocks check transfer.
Text and the other corpora are guardrails. Compare like inputs, placements,
builds and worker counts. Report public and forced paths separately.

Budget ends 2026-12-27 02:31:47 UTC. Reserve time to record the result and
release the lease. Use the local four-CPU quota only for correctness, code
generation and mechanism checks. No VM time as evidence of i9 speed. One
attempt per distinct reviewed workstation registration, no repeat to change
a verdict. No alternative hardware, peer launch, production merge or release.
A blocked physical test stays pending. Preserve the exact next action.

Before a comparison commit its prediction, statistic, controls, validation and
decision. Keep misses, refusals and failed arms. Check summed resource costs
including selection, recovery, thread setup and memory. Build only two or
three of a priced set after a ceiling earns a trial. On failure use the
observed obstruction to price a materially different set. Finish on a
decisive obstruction, exhaustion of credible levers, or the deadline.

Use rustc 1.99.1 (58cf8f9c3), locked dependencies and matched default and
JCC32 builds. Compare the intended machine code and route counters. Require
exact bytes on every block, the entire output, CRCs and the same public error
kind, block and bit on malformed inputs. Include fallback and reuse after
refusal. Any new or changed unsafe boundary needs independent B5 scrutiny.
Use the pinned x1 windows and ×4. Reserve the separate December dump prefix
(`bench/wikidata-distinct.json`, 3,532 blocks) for held-out checks. No fitting
on its outcomes. No retained per-file state or input recognition.

## A. Existing i9 evidence, before computation

This is a retrospective reconstruction. The headline, earlier readbacks,
cost map and sample row formats are already known. These are consistency
predictions for the arithmetic, not blind predictions of new measurements.

* The release run should have 12 successful pairs at 10 and 20 requested
  threads, with ×4 call medians in 122–130 ms and within 3% of one another.
  Source dispatch predicts ten workers at both requests. Inspect 1 and 8
  threads separately and mark a missing matching cell unknown. Never scale a
  one-copy result to four, or treat a streaming run as ten-worker placement.
* Compute each ledger on its own rows. With N simultaneous worker places, T
  call wall and B summed, non-overlapping block-stage time, the accounting
  residual is N×T − B. Separate candidate search, measured other work and
  unbracketed time where the counters permit. Do not subtract an earlier
  release's B from today's T. In the 0.5.33 stage harness only repetition
  zero keeps output past the timer. Use those rows for a closed historical
  ledger and show the later rows separately. Predict 2–3 ms equivalent
  search and less than 10 ms total non-block time at ten workers there.
  Check the timer's unit before interpreting any residual as idle.
* `ab` records process CPU, not call CPU. The rough proxy
  (CPU − (process wall − API wall)) / API wall assumes single-thread busy
  work outside the call. Test plausibility against N and against the
  matched in-call usage in the older output-reuse evidence. If the proxy
  exceeds N, keep the discrepancy and leave occupancy unknown. Never clamp
  the discrepancy into a claimed zero wait. Expect <5% uncovered capacity
  in the older usage rows, following the local-finish-schedule readback.
* Use matched contended-first-touch rows for kernel and page costs. Faults
  inside a bracket are a subdivision of that bracket. Keep unprofiled kernel
  time, costs shared across stages, and unsupported causal splits unknown.
  Separate total work, occupancy and the cost to remove throughput deficits.
  Validate receipt pin, exit, archive digest, input, grid and output wherever
  recorded. Rejected rows invalidate that comparison. Report mean identities
  or whole matched rows as well as medians, never a sum of marginal medians.

The first checkpoint after this protocol is the ledger and ownership audit.
Only then price interventions. The model matrix is stale at entry. The
0.5.35 planner is a source of provisional prices only. Its overlap factor
applies to combined forecasts. Earlier scope includes direct-route-wall-ledger,
x4-core-ms-ledger, local-finish-schedule and epoch-edge-scratch-ownership.
The live streaming, word-copy/CRC and strip-position investigations retain
their own scopes.
