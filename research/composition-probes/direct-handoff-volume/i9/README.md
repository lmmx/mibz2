# One reviewed comparison of the sparse handoff

Status at 05:04 UTC, 26 December 2026. This is a **proposed** registration.
There is no workstation result or signal. The question, forecast, one
attempt, workload, elapsed brackets and decision were [frozen](RULE.md)
at `a8e6880de`, with the [budget correction](BATCHES.md) at `a316978e4`.
The candidate is exactly `s.patch` and `sparse.rs` from
`fd3c78d97`, re-applied only to a private clean archive of the verified
decoder source. The four public binaries contain no in-decoder meters.
Two separate builds add the [accounting](meter.rs) hooks. All share the
same [benchmark-only resource probes](resource.rs). No production edits.

## What the test records

* The API pair is the existing `ab` interval from read completion to return.
  The resource probes are just outside these marks. They add small costs
  to read and verification, also visible in child wall. The first and
  last CPU reads bracket the API. Values include the ordinary sampler.
  Its whole-run time is reported as a sensitivity, never silently
  subtracted from API CPU. Minor faults count events in the process.
  They include scratch, metadata and stacks. Their latency stays unknown.
* Scan and pool spans use independent worker event pairs. Capacity starts
  at the API read mark, ends at the API return mark, and uses the scan
  width. Charge each place from the beginning of the scope to its worker
  entry, its active span, its time from exit to the last exit and the join
  tail. `pool_cap` is the unused place-time if fewer workers decode.
  For each worker subtract exclusive plan and finish jobs, timed mutex
  acquisitions and condition waits from its span. Name the remainder
  `dispatch`. It includes critical sections, announcements, bookkeeping
  and the measurement itself. Each condition wait includes relocking.
* Prefix lag goes from a plan end to the latest plan end up to that block.
  The next lag goes to finish start, so includes publication, queueing,
  growth if any, scheduling and possible pauses. Neither is idle time.
  A change of thread counts the bytes assigned to a different consumer.
  It cannot identify a cache line or a DRAM transfer. Wire, lags,
  `after_last_write_ns` and resource figures overlap the primary ledger.
* A separate VM driver [logical.py](logical.py) replaces timestamps with
  ordered integer events. The clock fixture checks the exact output, each
  job once, the budget identities and the growth case. Its ordered units
  cannot measure time. Use `python3 -B "$P/i9/logical.py" "$S" --build-and-run`
  on the [local inputs](../S-HARNESS.md). Use a new scratch area per replay.

## Before review

Generate the schema-2 plan with [registration.py](registration.py) on
the review branch. [keep-raw.patch](keep-raw.patch) is the complete small
change to `bench/coop_measure.py` proposed on that pin. The existing
driver keeps `samples` and `machine` and drops the original records.
The opt-in adds measured records to `machine` under the batch checksum
after registration-order matching. No warmups, new execution mode, change
to normalization, grid verification or trusted host procedure. The same
grid verifies against the existing default branch. The scorer checks the
raw and normalized records against one another. It tests both native and
housed identity rules. Keep the regimes separate.

Local validation before applying the proposal to a reviewed pin, from
the repository root, with `P=research/composition-probes/direct-handoff-volume`
and an empty scratch subdirectory `$tmp`

    mkdir "$tmp/bench"
    cp bench/coop_measure.py "$tmp/bench"
    patch -s -d "$tmp" -p1 < "$P/i9/keep-raw.patch"
    COOP_MEASURE_MODULE="$tmp/bench/coop_measure.py" PYTHONPATH="$P/i9" \
        python3 -B -c 'import validate as v; v.check(v.reg.registration())'

On the pin, `python3 -B "$P/i9/validate.py"` also checks the actual registered
plan and compiles and validates all six binaries through the parent
`ab validate run`. No benchmark or corpus download in that command.
The first discarded warmup verifies / assembles the actual files from
pre-existing checked corpus bytes or immutable bench-data pieces and
the pinned scale-16 source. Each launch passes one verified path.
Subsequent validations recheck the private assets. The outer grid sees
the four immutable file descriptors.

S alone has four batches of three rounds and an effort ceiling of 6,000 s.
The investigation ceiling stays 7,200 s. Any unused allowance could only
cover a different comparison if independently earned and reviewed.
It permits no repeat of S and requests no additional row.
The [scorer](score.py) takes the exact 40-hex reviewed pin and the
directory of its verified final cooperative bundle, in that order. An
incomplete or invalid result confers no second attempt.

Next, finish the full library, logical and compiled-child checks, then
take the unchanged comparison to the normal independent review and CI
gates. Preserve a separate moving branch for the launch experiment.

### VM records at 04:35 UTC

[Logical accounting](../results-S/logical.txt) matched all twenty
calls, including the forced second epoch. These are default-layout
event-clock copies of control and S, run without `ab run`. Both use the
ten-core machine fixture only for choosing the route. Ten and twenty
requested give ten workers on both files. At 1, 8 and 4 the direct calls
are forced. Across widths there are 431 jobs of each kind and 232
reached wirings on the windows, 256 and 193 on the distinct prefix.
No identity cost or timestamp is compared. Six synthetic scoring and
four accounting unit tests passed, including corruption and housed-host
checks. The unrestricted JCC32 library suite also finished with 342
passes, 7 ignored and just the same policy failure as default. The
unchanged default baseline reproduces the same policy assertion. Full
four-CPU replays are ongoing.

### Source roles and corpus rehearsal

Master advanced to `1e842bc17d6d` while the checks were in progress.
That change added a default to the streaming reader. The experiment
answers the registered 0.5.38 question. `prepare.py` now archives
`935239c7f9ea` for **both** decoder roles even on a later review pin.
The pin supplies the reviewed procedure and the verified delta. Record
both hashes and the source tree in each binary's proof. Reject drift
in the compiler pin, lock, benchmark sources, decoder object IDs or S
overlay. If a shallow checkout lacks the base, validation retrieves the
exact commit. The six score and four meter tests passed with these checks.
Behaviour on a later parent needs a separate transfer check.

Both input paths were rehearsed locally. The existing inputs checked
against all four descriptors. Rebuilding the window corpus required
`lbzip2`, missing on the first attempt. With that dependency available,
all 431 blocks matched the independent decoders and the rebuilt file
matched the registered hash. The contiguous dump prefix stops inside
the following block as expected. Cutting to the first 3,532 valid
blocks reproduced the registered distinct hash. No decoder elapsed
times were collected.

### Registration rehearsal, 05:28 UTC

The isolated review branch starts on `a60552acc7de`. The recipe files
there are covered by the short `direct-handoff-volume-i9-queue` run
reservation. Its live row is for the pin's validation manifest only.
Do **not** merge that row as a queue request. The standard reviewed
route requires the exact independent review and green checks, an
authorized append on fresh master with the final identifiers, and
verification of the resulting ready and receipt tags. Preserve all
existing rows. No signal has been sent.

The generated registration checked against the submitted inputs.
The scorer and meter tests passed again on this branch. All twelve
`test_workstation_queue.py` tests passed. Twenty cooperative measurement
tests passed with one skip. The skipped test requires a built parent
and performs timed comparison runs. Keep this VM to validation.
`frontier.py check` reported zero errors and its warning for changes to
the protected queue. The standing queue authorization is in
[Operations](../../../../frontier/OPERATIONS.md), effective for a frozen
reviewed green comparison. The independent review is still required.

Next, finish the library witness and six-child staging, then validate
the exact pin. A complete stage split and a public wall comparison still
need the workstation. No proxy can satisfy that requirement.

### Exact review and CI, 05:54 UTC

[Review #4100](https://github.com/lmmx/mibz2/pull/4100) is open at
`df265e0787fd0e9f445748cb6e45ea6f175d5079`. This is the isolated
`research/direct-handoff-volume-i9` branch. Its live row supplies
the validation manifest. Keep the branch fixed and unmerged.
The short scheduling reservation was released after publication.
There is no signal and no workstation measurement.

The [S public checks](../S-CHECKS.md) passed in both layouts. The local
preliminary build of all six compiled children finished. Each answered
`ab validate/1 parallel`, the eight loop signatures matched within
each pair and only the plan changed among the inspected kernels.
That rehearsal began at `a8e6880de` before the later role checks,
archived the identical source objects from successive research
checkpoints and predated the `decoder_base` field. For a scorer
compatibility check only, supplied the verified base in memory.
The stored rehearsal files were unchanged. This is not the pin proof.

The [CI validation](https://github.com/lmmx/mibz2/actions/runs/51904095480)
passed at the exact PR head. The read-only admission verifier accepted
the pin's recorded key against the plan, branch and validator inputs.

    python3 bench/ab_recipe_ci.py admit df265e0787fd0e9f445748cb6e45ea6f175d5079 bench-direct-handoff-volume-i9 lmmx/mibz2

### Validation complete, 07:59 UTC

The repository gate accepted all 24 applicable checks and omitted
eight by policy. The separate traced local validation at this exact
head passed with six compiled children and no uncovered commands.
It reported recipe key
`b91fa55b859865ca46741e2ef625d34dcf1911238d304b5e98fc9c289ae26547`,
no attempt and no run ID. No independent verdict was present at
this check. Keep the pin unchanged and recheck the gates before
using an eligible independent verdict. Only the normal reviewed
queue procedure can request the one physical comparison.
