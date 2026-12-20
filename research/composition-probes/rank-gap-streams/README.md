# Retained-rank streams

Investigation `decoder-composition--rank-gap-streams`, mechanism
`retained-gap-arena`. [Dated notebook](../../../docs/journal/2026-12-20-astra-codesign.md).

## A. Frozen comparison before new data

Can the split MTF producer keep positions in retained coordinates,
discard the intermediate absolute strip array and supply the exact
two lists that induction consumes at lower *paid* cost?

* Base for the price map and proof library is `81fa0b72d2670e728467c28af58e87a15e47bd52`.
  Source control for both arms is `6efb039ecb2ed8d5ecc57b51a078aac3f16a36de`
  (#3780), features `par-fused,worker-kernel-stack,split-flatq`.
  Use a disposable export, with Rust 1.90.0, release profile, default and
  `-C llvm-args=-x86-branches-within-32B-boundaries` (jcc32).
* Wikidata level 9, SHA-256
  `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
  All 431 blocks, Open IDs from `research/cost-map/results/block-costs.tsv`.
  First 117 Open blocks for price calibration, last 116 for prediction.
  No tuning against held-out times. Single-copy counts scale by four.
  Measure on one pinned CPU here. Physical 10T claims require a separate
  validated i9 run.
* Require positive net room of at least 1 ms on the ×4 worker wall in
  the free-construction oracle before writing a kernel. Check Lean counts
  against independent executable counts on small columns, then charge the
  full 233. Use training microprices for new operations and
  `research/cost-map/plan.py` for the paid estimate. Freeze this estimate
  before measuring the combined kernel. Report fitted and predicted
  times separately. Explain a miss exceeding two percentage points.
* Require the same retained rank for the primary, byte queues, width and
  label at each node, orders on both axes up to a consistent renaming,
  then identical bytes, lengths and CRCs on all 233. Account for the
  boundary singleton, empty gaps, trailing gaps, arena limits, retries,
  unselected blocks and space. Keep a checked fallback. A prototype also
  requires full-file and malformed-input parity and independent B5 review
  of any unsafe changes before submission.
* Two variants at most for A. First try sequential ranks and contiguous
  domain nodes. A distinct follow-up may change how gaps are issued if
  their price binds. For each, up to 11 paired training microbench rounds,
  15 paired combined rounds per build after warm-up (rotate arm order).
  Report median paired ratios on train, held-out and all blocks. Continue
  to a decoder prototype on exactness, at least 1% projected whole-wall
  gain and a positive held-out combined saving in both builds. A smaller
  reproducible gain stays available for composition. A tie, reversal or
  failed contract stops that arm. Record any repair separately.
  Budget for A is three hours here and zero i9 time pending a separate
  registration. These screens leave standing production policy unchanged.

The ordered arena of #3501 retained the absolute strip input. The old
setup-only screen (dead-ends row on Open setup) kept post-MTF expansion
and arena creation. Removing only the image index has little room.
Selective partial contraction, split-overlap endpoint selection, implicit
proper ties and popcount-free ranks change other operations. None supplies
this split-front coordinate handoff.

## Reproduction

From the repository root with the pinned Lean toolchain and Rust 1.90.0,
set `W` to an empty scratch directory. The control commit must be present
in the local object database. Keep exports outside tracked source.

```sh
P=research/composition-probes/rank-gap-streams
PIN=6efb039ecb2ed8d5ecc57b51a078aac3f16a36de
mkdir -p "$W/stack"
git archive "$PIN" Cargo.toml Cargo.lock README.md src examples tests benches | tar -x -C "$W/stack"
(cd "$W/stack" && cargo build --release --locked --lib --features par-fused,worker-kernel-stack,split-flatq)
(cd research/lean-bwt && lake build)
python3 "$P/price.py"
python3 "$P/census.py" "$W/stack"
```

`census.py` runs the Lean executable before any full counts. The cost
table's `mtf_runs` means capped records. [Counts](results/counts.tsv)
and [check output](results/census.txt) are per copy.
