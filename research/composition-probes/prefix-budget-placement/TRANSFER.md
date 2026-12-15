# Prospective i9 transfer screen

Does the pressure-repaired direct placement retain the fast 10T
Wikidata result while avoiding #3430's loss on longer text?
Production on 15b5aaa03f39918cf88b4a2cc1d1e7ae68d8ca7b is the
baseline. The fresh allocation failures, new geometry, measurements
and limitations are in [the development record](README.md). All four
inputs and the old receipts informed development. Only the new pin's
prospective results count here. One comparison, no adoption authority.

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
is an error. No worker or allocator overrides.

| unpinned i9-10900K | Wikidata | text | text ×8 | random |
|---|---:|---:|---:|---:|
| 4T | public | public | public | public |
| 10T and 20T | 10 | 8 | 8 | 3 |

These numbers count workers in the decode phase, including the
caller. The preceding candidate search uses at most ten workers
including the caller and joins before decoding. Throughput uses
209,700,196 output bytes for Wikidata. The guard requires the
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

## Decision

* Two complete batches of eight paired rounds. One warmup per batch,
  60 s settle observation, 2 s checks, 100 ms prespin, unpinned, sysfs.
  Max 1,200 seconds each and 2,400 cumulatively. Yield between batches.
  Preserve release priority. No inference from partial data.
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
* SCREEN-PASS merits production-port work under normal authority.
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
python3 -B "$p/check_zero.py" target/zero-check
# After final receipt and digest verification only
python3 -B "$p/physical.py" "$bundle" "$pin"
```

The validator invokes `ab validate run` on both registered batch
plans. A real comparison uses the cooperative queue after independent
exact-head review, CI and the normal row and ready-signal gates.
