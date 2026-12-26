# Direct handoff investigation · stopped at the owner's request

26 December 2026. Continue from `research/direct-handoff-volume`.
The final evidence commit is `a90a20680b7082dfef641bdee3cf3d63532b6e5f`.
No builds, measurements or investigations remain running. This handoff
supersedes interim status notes in the individual reports.

## First action for the next session

Leave [PR #4100](https://github.com/lmmx/mibz2/pull/4100) as it is.
**No workstation attempt.** No production merge, release or queue action.
Refresh the frontier from current master and check live holds before
taking over. The original lease was for
`decoder-composition--direct-handoff-volume`, mechanism
`direct-post-ranks-plan-finish-traffic`. Use a fresh lease if resuming.
Do not reuse an old session ID or touch another investigation.

    python3 frontier/tools/frontier.py brief --rules --can shell,rust,long-context,python,git,gh,repo-write,math

The next technical step under renewed authority is a **read-only check
for a qualifying independent review of that exact PR head**. The last
review reading (12:33 UTC) had none. Without one, the i9 comparison is
blocked. No self-review, replacement PR, second CI request or alternate
timing route. The first local handoff check is
`python3 -B "$P/paired_archive.py"` with P as below. It reads saved data
without a decoder build. Keep any failure distinct from the completed
profile check. If the owner later authorizes the normal workstation
path, follow `frontier/OPERATIONS.md` and `bench/cooperative/LIFECYCLE.md`
on current master. Only one attempt under [the original decision](i9/RULE.md)
and [corrected budget](i9/BATCHES.md), four batches of three measured
rounds. Any failed, noisy or incomplete result stands.

## Best candidate and PR caveat

**S** is [s.patch](s.patch) plus [sparse.rs](sparse.rs), committed at
`fd3c78d9746592e93568ec7188e05777545a8e43`. Both arms use archived
0.5.38 source `935239c7f9eabd1a01b87fd8a29988d78bde0fb6`.
The **exact validation pin** awaiting independent review is
`df265e0787fd0e9f445748cb6e45ea6f175d5079` on
`research/direct-handoff-volume-i9`. The research branch moves separately.
There is no production source change. S reuses the existing vector writer
and recovers the small ordered list of overlapping bands from the links
for the length editor. No public API or unsafe implementation changed.

The PR is **validation only**. It contains a live manifest row for CI and
a protected queue-file change. That row is not a request on master.
The [warning](handoff/review-check) records the authority issue.
Do not merge it. The temporary administrative hold ended after publication.
The exact head had 24 applicable checks green, eight omitted, a passing
[workflow](https://github.com/lmmx/mibz2/actions/runs/51904095480) and
a [traced rehearsal](handoff/review-leg.json) with all six children and
no uncovered commands. The rehearsal has no run ID or attempt. Current
master or gate drift must be checked separately. The PR intentionally
pins the original dispatch source. [Transfer](TRANSFER.md) tested S
against the later published reader independently.

## Numbers worth retaining

* [Ledger](LEDGER.md) at `1500916f6` before [28 prices](PRICES.md)
  at `16cc7c193`. The default 0.5.33 instrumented first calls averaged
  156.87 ms. Of 1,568.73 worker-ms, block stages used 1,445.20,
  discovery 27.69, measured other work 27.62 and uncovered lifetimes
  68.22. The matching stage sum on 0.5.38 is unknown. Its release ×4
  median was 125.7675 ms. Ten and twenty requested both select ten
  direct places. One and eight normally stream.
* [Charged residual](EXIT.md) at ten was 3.93–6.69 ms per place.
  Perfect packing at fixed charged CPU offers at most 6.72 ms on the
  median with these clock assumptions. Worker teardown can outlive API
  return. This is no unconditional bound on in-call idle time. The
  target requires 41.89 ms. Faults and stalls can be inside stage time.
* S reaches 928/932 full blocks. [Original forecast](i9/RULE.md)
  **1.107 ms saved, 124.66 ms, ratio 0.9912** on ×4 ten, uncertainty
  ±1.5 percentage points. No i9 speed claim. [Local checks](S-CHECKS.md)
  cover 6,166 blocks, 34 public cases and 2,084 mutations/guards per
  build, both layouts. Guest instructions in the complete wiring
  boundary fall 28–32% across inputs and layouts. Every affected
  Wikidata and held block improves there. The whole-call guest saving
  is only 1.18–1.33% in the [cache accounting](CONSUMER.md).
* [Stress](DENSITY.md) charges 79–81% of the gross benefit to recovery
  in high overlap. [Two members](INDIVIDUAL.md) cost more instructions,
  worst +1.60%. None lost with the branch penalty, a forecast miss.
  A one-miss aligned discrepancy remains diagnostic. With a hypothetical
  5 ms plan delay, block 718 reversed the default modeled benefit to
  a 0.122 ms loss. [Packing](PACKING.md) retains every case and sign.
* [T](T-CHECKS.md) removed nine launches and [D](D-CHECKS.md) avoided
  124 cold or 41 warm fact reads in the direct fixture. They remain
  separate local candidates. Later fallback can repay D's deferred
  reads. Neither has an i9 timing. No fourth build. Scheduling alone
  at the historical prices, paying for preferred finishers, and
  reclaiming already-unbacked surplus output pages did not justify
  trials. Keep the recorded first-touch, placement and window stops,
  the owner's parked output API and other sessions' holds intact.

## Rebuild and check S

From the research branch root use a new writable scratch directory,
Rust 1.99.1 with locked crates cached, Linux, GNU objdump, Python 3.11+
and Valgrind 3.24 with libc symbols. Restore the three compressed
corpora per [S-HARNESS.md](S-HARNESS.md#local-replay) and
[manifest](results-S/manifest.txt). Allow space for the 3,532-block
distinct reference. The staged overlays build default and JCC32.
No VM speed measurement.

    P=research/composition-probes/direct-handoff-volume
    S=$(mktemp -d)
    export RUSTUP_TOOLCHAIN=1.99.1
    unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    cargo build --release --offline --locked --example ab --example cut
    target/release/examples/ab gen "$S/guards" 16
    for phase in references mutations manifest; do
        python3 -B "$P/inputs.py" "$phase" "$S/inputs" --guards "$S/guards" || exit 1
    done
    for phase in stage build dis audit valid mutants count; do
        python3 -B "$P/local.py" "$S" "$phase" || exit 1
    done
    python3 -B "$P/library.py" "$S" --cpus 4
    python3 -B "$P/read_s.py" "$S"

The native policy test saw `5 cores of 4 CPUs` in both the original
and candidate. The full consistent-affinity suites passed, 342 control
and 343 S, seven ignored, plus the explicit ×4 witness.
For a local rebuild of the exact registration use a separate detached
checkout of the pin. This validates the recipe without launching a run.

    pin=df265e0787fd0e9f445748cb6e45ea6f175d5079
    git worktree add --detach "$S/validation" "$pin"
    (cd "$S/validation" && CARGO_NET_OFFLINE=true FULL=true AB_REQUIRE_TRACE=1 \
        python3 -B bench/ab_recipe_ci.py validate bench-direct-handoff-volume-i9 "$S/leg.json")

## Interrupted work and raw files

All interruptions below were intentional on handoff. **No pass is
claimed for an unfinished check.** See [hashes](handoff/SHA256SUMS),
[interrupt records](handoff/interrupted.txt) and
[partial logs](handoff/partial.tar.xz). Extract to a separate scratch
folder. Do not overlay partial files on fresh test trees.

* [Individual profiles](results-S/paired.tsv) and [queue replay](packing.txt)
  completed. [Raw profiles](results-S/paired.tar.xz) were repacked from
  the original files after interrupting the first archive command.
  Independent archive verification remains pending. Original wildcard
  failure, path sensitivity and aligned miss are in [INDIVIDUAL.md](INDIVIDUAL.md).
* [Capture](CAPTURE-RULE.md) stopped after both default traces.
  JCC32 control was on `records`, JCC32 S was building. No final
  four-way verification. An earlier staging indentation assertion
  was fixed in [capture.py](capture.py). Its phases are `stage`, `build`,
  `trace` and `verify` after S and [density](DENSITY.md) preparation.
* [Newer-parent T and D](transfer/README.md#worker-launch-and-machine-facts-on-the-same-source)
  are incomplete. Default public, team and filesystem invocations and
  both disassemblies completed. The default library run was in T,
  aligned library in control, aligned public in T distinct and aligned
  team build in control. No final combined verdict. The original
  T and D results are independent of this supplement.
* [Locality](LOCALITY.md) already has 52 exact certificates. The
  [independent sweep](handoff/locality-partial.txt) stopped at 39
  outputs. Final sweep comparison remains open.
* [Additional raw receipts](handoff/receipts.tar.xz) contain original
  test, block, retry, trace and memory records. Generated references,
  compiled binaries, dependencies and duplicate decoded payloads stay
  out of Git. [Returned-byte hashes](handoff/returned-bytes.sha256)
  preserve the mutation output identities. No trace is a decoder input.
