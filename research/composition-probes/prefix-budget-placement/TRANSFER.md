# Prospective i9 transfer screen

Does the pressure-repaired direct placement retain the fast 10T
Wikidata result at ×1 and ×4 while avoiding #3430's loss on longer
text?
Production on 15b5aaa03f39918cf88b4a2cc1d1e7ae68d8ca7b is the
baseline. The fresh allocation failures, new geometry, measurements
and limitations are in [the development record](README.md). The corpora
and the old receipts informed development. Only the new pin's
prospective results count here. One comparison, no adoption authority.

## One prospective replacement

The [owner request](https://github.com/lmmx/mibz2/blob/b079b4e116291f9eca92121df3129a31e49c0134/docs/journal/2026-12-08-exchange/interventions/2026-12-15-1600-dot-direct-placement-x4.md)
adds an independently judged Wikidata ×4. Under LIFECYCLE §2 this
is a new registration before any run. Preserve the unattempted [×1
plan at 67301659](https://github.com/lmmx/mibz2/blob/67301659ea3f2f39b25122a3136ba24f2d9f2e5e/bench/cooperative/bench-prefix-budget-placement-i9.json)
as history only. No ready tag, queue entry, review, receipt or
matching ×4 comparison for this implementation was present. The
decoder and both budget ceilings stay fixed. One recipe, one queue
entry, one attempt. Require independent review on the new head.
Release work keeps priority, including 0.5.30.

## Contract

Use the registered cooperative plan `bench-prefix-budget-placement-i9`.
The same release example, built from one archived pin with the
`pooled-division` feature, runs both arms as external children. The feature
exposes the research modules. No production file in the repository is
edited. The control is the normal `mibz2-whole` arm. The challenger
`budget` pays for detection, selection, the entire attempt, failure and
fallback, just as it would in an API. The only inputs to the candidate
are the resident compressed bytes and requested width. The example
checks the actual returned width **after** decoding. A wrong route
is an error. Neither measured arm uses worker or allocator overrides.

| unpinned i9-10900K | Wikidata ×1 and ×4 | text | text ×8 | random |
|---|---:|---:|---:|---:|
| 4T | public | public | public | public |
| 10T and 20T | 10 | 8 | 8 | 3 |

These numbers count workers in the decode phase, including the
caller. The preceding candidate search uses at most ten workers
including the caller and joins before decoding. Throughput uses
209,700,196 and 838,800,784 output bytes. The guard requires the
existing compatible machine, kernel and plan. Four threads exercise
the public fallback, including its selection cost. The timing charges
all allocations, candidate finding and sorting into stripe order,
construction, placement, checksums, final chain verification and
shrinking. Every byte is consumed in the measured child. API elapsed
time runs from resident input through complete Vec return. Full wall
also includes the read and serial hash. The process CPU and peak
resident set are reported at every width. Both wrappers enter the
same binary before the child's own measurement.

A refusal discards the whole speculative result. The only new
destination is one fallible initialized allocation bounded by
`min(24 * input bytes, 1 GiB, sum of block charges)`. Per-candidate
metadata is capped at 16,384 records. Each scanner checks that
cap at least every 64 KiB. Decode buffers are limited by the prior
planner's lookahead and the format's level. A successful decoder
can still retain the requested capacity if the allocator declines
to shrink. Other allocations can fail as in production. Verify the
address-space counterexamples and B5 independently before dispatch.

## What constitutes ×4

The plan pins both the original compressed input and the four-line
[concatenation descriptor](wikidata-x4.concat). The staged [reader](x4.rs)
accepts just those four literal lines. Both arms expand the compressed
input twice by doubling in the same read phase. That cost is in wall.
Each arm makes **one** call on the entire 47,419,732-byte input. Each
must return a fresh owned contiguous vector of exactly 838,800,784
bytes. No predecode, output recycling, cached member, or extrapolation
from a shorter result. Both arms pay their normal decoder costs.

Before the first sample a separate process in the same build checks
the actual repeated input, production output and direct 10-worker arm,
including byte-for-byte equality. That standalone check forces the
direct path even on a VM without the workstation guard. No timing
samples are taken. The timing children never receive any of these
buffers. An invalid length, width, hash or output aborts. The
independent plaintext reference is four copies of the ×1 oracle.

| quantity | digest |
|---|---|
| ×4 compressed SHA-256 | `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e` |
| ×4 plaintext SHA-256 | `02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf` |
| ×4 full-byte ab hash on every sample | `0bb184f44d120804` |

## Decision

* Two complete batches of eight paired rounds. One warmup per batch,
  60 s settle observation, 2 s checks, 100 ms prespin, unpinned, sysfs.
  Max 1,200 seconds each and 2,400 cumulatively. Yield between batches.
  The 15 cells each get 16 measured pairs. Expect about 10–20 min
  overall including build and settling. Preserve release priority.
  No inference from partial data.
* At the exact ready pin verify the final receipt and archive SHA-256
  before unpacking. Require the frozen roles and plan, source carry,
  executable and corpus digests, matching regimes, complete grid in
  registered order, positive phase times, accounting within budget,
  successful exits and expected output hashes. Invalid reports never
  pass. A wrong dispatch falsifies the corresponding route prediction.
* Use 16 paired ratios per file and width, matched by batch and round.
  Report medians and geometric ratios with pointwise 95% log t intervals
  from `bench/coop_decoder.geo_ci`. **Wikidata 10T API** must have an
  upper endpoint below one. Require a primary full wall win as well.
  Apply this separately to ×1 and ×4. Report each API and full wall
  median in ms and decimal GB/s for both arms, paired median API
  time saved, wins, CPU and median and maximum peak RSS in MiB.
  Throughput divides the exact output size by the median seconds.
  Other cells cannot rescue an inconclusive focal result.
* Apply PERFORMANCE-POLICY §2 rules 2 and 3 separately to API and wall,
  using `bench/primary_tradeoff.assess`. Both text lengths count as text.
  Include 4T. Record each loss. A primary loss outside the delegated
  envelope or random loss above 10% is owner-reserved. Defer random
  losses above 5% without the same-width 2× primary gain or the
  narrow ≤6% exception. Random is a synthetic incompressible guard.
  Weigh CPU under §2d. For peak RSS growth above 10%, require a ≥5%
  primary gain beyond noise at each timing boundary, bounded allocation
  and at most 64 MiB extra peak in every cell, using maximum candidate
  minus minimum control. Otherwise weigh explicitly before proceeding.
* Keep the four-input rule for ×1 intact. Apply the identical rule
  separately to ×4 with the same three guards. Neither size may rescue
  the other. Only two passes merit production-port work under normal
  authority. These pointwise intervals make no simultaneous claim.
  A miss, invalid measurement or inconclusive result ends this
  registration. Preserve any failure and do not rerun it unchanged.

## Reproduction and checks

Use a full checkout of the reviewed pin with rustc 1.99.1. From the root
of the checkout run the following. Validation only builds and parses.
The score and synthetic tests adapt the whole-pool-parallel-copy
scorer to this registration. The isolated build pulls everything it
needs from this pin without requiring a research branch on the i9.

```sh
p=research/composition-probes/prefix-budget-placement
pin=$(git rev-parse HEAD)
python3 -B "$p/physical.py" --carry "$pin"
just validate-bench-prefix-budget-placement-i9
python3 -B "$p/transfer.py" target/placement-tests
(cd target/placement-tests && cargo test --release --locked --lib --features pooled-division -- placed::contiguous)
(cd target/placement-tests && cargo build --release --locked --features pooled-division --example ab --example placement_pressure)
# The following untimed checks require the pinned input in corpora/ and Linux.
target/placement-tests/target/release/examples/ab check-placement-x4
taskset -c 0-3 python3 -B "$p/pressure.py" target/placement-tests/target/release/examples/placement_pressure
python3 -B "$p/check_zero.py" target/zero-check
# After final receipt and digest verification only
python3 -B "$p/physical.py" "$bundle" "$pin"
```

The [pressure check](pressure.py) requires the public control,
direct placement and forced recovery on all three 80 MiB inputs,
at both four and ten requested threads with 680 MiB RLIMIT_AS.
It uses the same two-arena limit as the original pressure witness
only in these child processes. Every output SHA-256 must match.
Those thresholds remain separate from the timed i9 comparison.

The validator invokes `ab validate run` on both registered batch
plans. A real comparison uses the cooperative queue after independent
exact-head review, CI and the normal row and ready-signal gates.
