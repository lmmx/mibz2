# Preference swarm 6 — lmmx/mibz2 — Physical qualification of the five outstanding Wikidata acceleration candidates

Execute one finite independent preference swarm under frontier/SWARM.md, targeting six peers subject to actual permitted headroom.

Shared preference for independent adversarial review, physical qualification, experimental integration, workstation admission and completion of the five existing investigations #3481, #3503, #3497, #3498 and #3501.

**Prioritise #3481 and #3503.** Both produced encouraging, independently measurable improvements during the previous controlled VM investigation.

The objective of this wave is to get all five candidates independently reviewed and onto the physical i9 wherever scientifically and mechanically eligible.

Time is of the essence. We have substantial executable research awaiting physical determination. We are eager to convert these inventions into production improvements. Pursue eligible work through review, remediation, integration, queue admission and signalling within this wave wherever possible.

The previous swarm successfully serialised heavy VM workloads. Continue that discipline without exception.

## Current release and performance context

Read fresh origin/master, the latest frontier, existing holds, active PRs, receipts and workstation queue before acquisition. This document is a launch brief. Use current origin/master for work and treat the heads and status below as historical observations.

The unrestricted released-version Wikidata ×4 comparison in #3573 established the following on the physical i9-10900K, complete public `decode_parallel` returning a fresh contiguous `Vec<u8>` containing 838,800,784 output bytes.

| Release | Unrestricted threads | Time | Throughput |
|---|---:|---:|---:|
| 0.5.30 | 10 | 183.1 ms | 4.580 GB/s |
| 0.5.31 | 10 | 170.8 ms | 4.912 GB/s |
| 0.5.31 | 20 | 170.7 ms | 4.914 GB/s |

The subsequent #3491 physical experiment, recorded in #3576, achieved 5.020 GB/s for direct-page spelling, 5.229 GB/s for unfused settlement and 5.245 GB/s for fused settlement. Fused API time relative to .31 stock was 0.9307 [0.9206, 0.9408], with CPU ratio 0.9363 and essentially unchanged peak RSS.

The production port #3577 merged at `631ac4bf1da89f204908f27955cd4b8661880d51`. Its independent production comparison against released .31 is the subject of #3579.

The Claude release campaign owns that production transfer and release qualification. Do not duplicate or interfere with its work. Preserve release priority and check fresh evidence for its latest result.

The five investigations in this wave may provide further improvements for 0.5.32 or its immediate successor. We want to establish the next substantial improvement beyond 5.245 GB/s. Our stretch ambition is 5.5 GB/s, followed by 6 GB/s and ultimately 10 GB/s. These ambitions guide priority. Frozen scientific acceptance rules remain binding.

## Primary opportunity 1 — #3481

**Deferred interval tours, earlier publication and direct final spelling**

- Last observed head `9fccbaef0b383fb4b366bed1f7a672886a15d9b4`
- Investigation `decoder-composition--bwt-interval-rle1-tilecrc-spell`
- Registered recipe `bench-deferred-interval-tour-i9`

Read the following on the investigation branch.

- `research/composition-probes/bwt-interval-rle1-tilecrc-spell/followup/README.md`
- `research/composition-probes/bwt-interval-rle1-tilecrc-spell/followup/PROTOCOL.md`
- `frontier/deltas/2026-12-16-bwt-interval-rle1-followup.md`
- `bench/cooperative/bench-deferred-interval-tour-i9.json`

This is our highest-priority architectural candidate. The prior investigation eliminated intermediate pre-output materialisation for 99.996% of Wikidata output but suffered severe VM contention. Its original HOLD remains preserved.

The previous qualification swarm then conducted a prospectively registered 175-child follow-up under exclusive heavy-work locking.

The new Q3 (Q_EARLY) construction combines earlier publication of the exact edited output length, worker-local RLE tape, cache-resident final spelling, direct writing into the permanent disjoint destination, preservation of useful construction state through declined speculative placement, economical direct spelling and inline long-word copying. It uses entirely safe Rust with `forbid(unsafe_code)`.

### Controlled VM results on Wikidata ×4

| Comparison | Time ratio and interval | Wins |
|---|---|---|
| Q3/stock API | 0.9272 [0.8784, 0.9788] | 7/8 |
| Q3/stock CPU | 0.9057 [0.8662, 0.9469] | 8/8 |
| Q3/Q2 API | 0.9147 [0.8603, 0.9726] | |
| Q3/B3 API | 0.9821 [0.9453, 1.0204] | 6/8 |
| Q3/#3491 fused API | 0.9471 [0.8873, 1.0109] | 6/8 |
| Single-core prefaulted algorithmic comparison | 0.8963 [0.8424, 0.9537] | |
| Quota-matched fresh four-worker comparison | 0.9623 [0.9402, 0.9850] | |

Peak RSS fell by 5.7 MiB. All six DEVELOPMENT gates and all four EARNS-I9-PACKAGE gates cleared. All 657 disturbance cases matched.

The fresh comparison against #3491 fused is encouraging but unresolved. Establish this relationship on the actual workstation through an appropriately registered comparison.

Recover the complete qualification package. Perform substantive independent exact-head adversarial, safety, implementation, scientific-contract and queue review.

Verify that the intended direct-writing mechanism is genuinely active, that the implementation preserves all fallback and error obligations, that the physical plan has the correct controls, and that the measured implementation corresponds to the successful VM construction.

Where eligible, complete integration, acquire the queue row, admit, signal and verify physical execution. This investigation has earned its physical opportunity. Avoid leaving it behind merely because a previous research-only version had an inconclusive verdict.

## Primary opportunity 2 — #3503

**Projection of RLE1 edits, output length and CRC from live OSF spelling pages**

- Last observed head `0442a36ba25ab45c7b1fda52feda6c666fd9b950`
- Investigation `decoder-composition--flat-outq-wide-spell-lifetime`

Read the complete current investigation under `research/composition-probes/flat-outq-wide-spell-lifetime/`, including B5.md, RECOVERY.md, runs.diff, the direct-placement implementation, monoid-direct/README.md, its two prospective protocols, the frozen negative results and the successful controlled replication of the project arm.

Distinguish three generations of work.

1. The historical lent-only plan was withdrawn. Preserve that disposition.
2. The earlier direct-placement timing grid was invalidated because of the VM topology assertion. Preserve that invalidation.
3. The most recent controlled follow-up established a reproducible VM improvement for the project arm under verified topology and exclusive measurement locking.

The two new word-monoid constructions remain HOLD. Prioritise the **project** control. Its two independent eight-round controlled VM comparisons against .31 stock produced the following results.

| Metric | First | Replication |
|---|---|---|
| API ratio | 0.9302 [0.8761, 0.9877] | 0.9287 [0.8831, 0.9766] |
| API wins | 6/8 | 6/8 |
| CPU ratio | 0.9260 | 0.9297 |
| System CPU ratio | 0.8657 | 0.8165 |
| RSS ratio | 0.9916 | 0.9906 |

Callgrind instructions fell 11.92% and data writes fell 19.77%.

I explicitly authorise pursuing a separately registered physical qualification of the successful project construction, subject to the repository's ordinary independent B5 review, evidence, experimental lifecycle and workstation admission requirements.

Do not simply reactivate the withdrawn historical plan.

- Independently review the preserved implementation, runs.diff, safety boundaries and original invalidation.
- Independently confirm the successful project configuration and its actual exercised route.
- Prepare a fresh, prospectively frozen physical qualification package for project.
- Prefer a matched comparison against released .31 direct placement and, where scientifically appropriate, the #3491 production mechanism.
- Attribute the benefit from earlier RLE1 projection, CRC work, buffer lifetime and direct placement without an unnecessarily expensive factorial grid.
- Verify that all earlier work is fully charged to the complete public API.

If the existing PR is appropriately integrated as a research record before the physical package is registered separately, follow the ordinary lifecycle. Preserve independent ownership between implementation, registration and review.

The intended outcome is an independently reviewed, executable physical comparison of project on the i9.

## Secondary physical qualification opportunities

### #3497 — Interval-certified RLE1, tile CRC and wide spelling

- Last observed head `dca6f3e5bd15706388f580d7cedd8c3558dab1df`
- Registered recipe `bench-interval-rle1-tilecrc-i9`

The previous swarm corrected the direct-placement `buf.pre.clear` handling and completed the eight-arm 2×2 comparison. Compiled recipe validation passed. Earlier VM evidence reported 7.65% lower whole-output wall time and 4.58% lower user CPU.

Independently review the revised exact head, including the new placement implementation, historical review findings, batch costs, guard scoring, actual route activation and attribution of component effects. Complete integration, queue admission and signalling wherever eligible.

### #3498 — Guarded OSF page settlement

- Last observed head `bbb035ef60b25e98ae8cc2b052231e40e276457a`
- Registered recipe `bench-osf-settled-guarded-i9`

The previous swarm rebased the qualification package and corrected the direct-placement integration. It has a four-arm factorial comparison and passing compiled validation. Earlier VM evidence reported approximately 5.93% lower whole-output CPU.

Read the earlier independent review 6370034345 carefully. In particular, independently verify that the old silent bypass of the new settlement mechanism in direct placement is genuinely closed.

Verify stock, standalone settlement, standalone SelfDesc16 and combined execution. Establish that the registered scorer distinguishes settlement's benefit from spelling alone. Complete integration, queue admission and signalling wherever eligible.

### #3501 — Packed quantum traversal, uninitialised output and spelling composition

- Last observed head `9f0dd122233670293529d9c125a30a8d0c129ea2`
- Registered recipe `bench-packed-quantum-uninit-spell-i9`

The previous safety review passed the earlier implementation, including Valgrind. The previous qualification swarm remediated the validation handshake, added the missing validator and carried the registration onto the .31 baseline.

Earlier VM work found approximately 7% lower reader CPU and 6.36% lower four-thread whole-output CPU on Wikidata ×1.

Perform fresh independent review of the repaired exact head. Pay particular attention to initialisation safety, unread storage, evacuation, packed representation and the actual measured direct whole-output path on Wikidata ×4.

Ensure the proposed physical experiment answers a continuing release-relevant question in light of #3491 and the completed #3502 result. Complete integration, queue admission and signalling wherever eligible.

## Critical measurement requirement — serialise all heavy VM work

The previous swarm successfully established and used a shared exclusive heavy-work lock. Preserve that mechanism for this entire batch. I explicitly require cooperative serialisation of disruptive VM workloads across all six independent clones.

Reuse the existing host-wide lock when available at `/tmp/mibz2-antigravity-1001-heavy.lock`. Where the runtime differs, resolve the equivalent shared absolute location once before fan-out, such as `${XDG_RUNTIME_DIR:-/tmp}/mibz2-antigravity-${UID}-heavy.lock`.

The launcher must verify that every peer can access the same lock namespace and that mutual exclusion actually works. Communicate the identical absolute path to all peers as a common operational constraint. Do not create separate per-clone locks.

Use flock or an equivalent reliable OS-level advisory lock with automatic release on process termination.

```bash
flock -x -w 900 "$MIBZ2_HEAVY_LOCK" bash -lc '<complete heavy workload>'
```

- Exactly one heavy timing grid, benchmark, Callgrind run, hardware simulation, memory-pressure experiment or substantial stress test may execute across the swarm at a time.
- Heavy Rust builds, fat-LTO compilation, substantial test suites, Miri workloads and disruptive validation builds must participate in the same exclusion protocol.
- Preserve parallelism for implementation, review, code reading, lightweight checks, Git operations, evidence inspection, scorer review, PR preparation and CI monitoring.
- Keep each matched experimental comparison, including its controls, candidates and prescribed warm-ups, within an uninterrupted exclusive measurement window. Prepare inexpensive prerequisites beforehand.
- Acquire the lock before checking ambient conditions and warming up. Release it promptly after the heavy workload and its children have finished. Never hold it while awaiting CI, GitHub, the i9 or ordinary administrative work.
- Bound waits and give other peers fair access. Avoid orphaned children and busy waiting. Record lock windows, CPU quota, affinity, ambient contention and actual selected routes. Check for unrelated host interference.
- Preserve unfavourable rows and frozen decision rules. Use targeted verification and complete all mandatory validation. Keep infrastructure work narrowly scoped.

## Independent review and physical delivery

Check live origin for all five. Avoid duplicate reviews, respect holds and favour coverage of outstanding work.

1. Inspect current source, registration, previous findings, live PRs and competing work.
2. Perform substantive independent adversarial review of B5 safety, exactness, scientific contract and queue fitness. Preserve producer and reviewer independence.
3. Where a review exposes a blocker, pursue the smallest adequate remediation through the frontier.
4. Authors and repairers must never self-certify. Obtain independent review of the final changed head.
5. Record the exact GitHub review verdict, SHA and reviewer instance. FIT TO QUEUE covers the registered experiment only. Production adoption requires its own evidence.
6. Resolve merge conflicts preserving shared `.just/bench.just` targets and inventories.
7. Refresh pins, checksums, staged overlays and scorer carry checks after rebasing. Recheck review coverage.
8. Verify required CI and integrate the reviewed PR. Inspect failed or cancelled jobs promptly, including macOS jobs. Use only documented exceptions. Continue other eligible work while CI runs.
9. Where eligible, acquire the queue row independently and integrate a queue-only PR behind release work.
10. Validate the actual pin, branch, arguments, child arms, corpus, worker count, budget and frozen rule.
11. Dispatch the authorised ready signal and confirm the remote tag and queue admission.
12. Check started, refusal, interruption, batch, evidence and ended receipts. Diagnose and repair mechanical errors within authority. A ready tag alone does not establish a physical start.
13. Verify returned archive digests, replay the frozen scorer on complete evidence and report Wikidata ×4 first. Partial batches establish progress only.
14. At an asynchronous boundary leave a durable handoff with the exact pin, expected evidence, scorer, decision criteria and next eligible action.

Keep going beyond review wherever an eligible delivery step remains.

## Workstation reliability

Read #3555 for exact queue arguments and admission, #3569 for refusals and interruptions, #3570 for unrestricted routes, #3572 for ready ancestry, #3573 for the baseline, #3576 for the #3491 scorer failure and #3578 for the untagged candidate.

The #3491 frozen scorer incorrectly required streaming-only `last_byte_s`. Before physical spend, test the scorer end to end on representative actual compiled child output. Check `api_s`, wall time, CPU, RSS, termination, hashes, malformed inputs and scientific failures. Verify matched builds, unrestricted dispatch, reachable reviewed ancestry after merge, exact arguments and realistic batch budgets including preparation. Guard against a squash merge losing the required head.

Preserve Claude release priority. Avoid duplicate expenditure. Assume no agent is present on the i9. Use the existing workstation queue and diagnose missing receipts remotely. Check for rejected pins and arguments before inferring that the workstation is asleep.

## Scientific priorities

Lead with the complete contiguous public API on Wikidata ×4 at ten unrestricted i9 threads. Distinguish API time from process wall time, summed CPU from elapsed time, reader from whole output, logical from physical traffic, individual stages from the complete decoder and VM results from i9 evidence.

Separate standalone gains over .31 from incremental improvements over #3491. Preserve frozen .31 controls. Preregister any additional comparison. Never add percentages from separate experiments. Consider simpler safe alternatives when results are close. Preserve exactness, malformed-input behaviour, CRC checks, limits, safety and fallback obligations. Record negative results.

## Execution and independence

Follow the scoped and independent-peer procedures in frontier/SWARM.md and applicable HARNESS-PROFILES.md settings. Give every peer the identical shared preference brief apart from its clone path. Each independently chooses and acquires distinct eligible work. No assignments or private missions.

Respect recovery priorities, release work, quiet periods, holds and limits. Use existing decoder-composition investigations where applicable. Prewarm the shared Rust toolchain, run independent own-clone preflight and verify shared quota and lock behaviour before fan-out. The launcher owns custody. Preserve work, release or transfer holds properly and independently audit departure for each peer.

## Final report

Give one concise table covering all five PRs. Include exact head, review ID and verdict, blockers, merge, recipe, expected duration, queue state, ready pin, latest receipts, results and next continuation as applicable.

Then summarise Q3 and project, the strongest supported comparisons against .31 and #3491, genuinely complementary mechanisms, lock windows, interference, any starvation and final custody. Distinguish queued, physically started, completed and scored work.

Execute one finite swarm of up to six peers. No refill, automatic successor or indefinite continuation.
