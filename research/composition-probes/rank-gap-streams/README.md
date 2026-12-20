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

## A1 price transfer and verification

For each build divide the i9 V6b control price by its local microprice.
Apply that multiplier to the *difference* between the two complete
three-part bundles. Price the primary correction and all fixed byte-table
work in the per-strip average. A bundle includes post-MTF finalisation,
index and sizing, then scratch-tape setup and both arena lists. All stages
use the same 117 training blocks. Inputs and reusable buffers are restored
before each timed bundle. Calibration times exclude the unrelated thin queue
pass, which is included in the combined test. A single multiplier for
these memory access patterns is an assumption to test.

Inject this one marginal cost into the planner as `extra_ms_x1`. Add
the resulting wall difference to the conditional #3780 anchor. Predict
the local combined ratio for `decode_owned` using worker cost after
subtracting magic and Huffman scans. Hold every other stage fixed, so
the test can expose cache or code layout loss after construction.
A measured local ratio is distinct from physical ×4 throughput.

The combined test uses the compact-symbol worker entry point
`decode_owned::<bwt::OpenCells>`. It includes admission, MTF, the
queues, induction, wiring, chase, spelling, RLE1, CRC and retries.
Check lengths and bytes against a full decode and check CRC inside the
worker on every block. The scanner and the return of reusable buffers
are outside the paired worker timers. This is a kernel screen.

```sh
for mode in micro worker; do
    python3 "$P/stage.py" "$W/$mode" "$mode"
    for b in default jcc32; do
        flags=
        if [ "$b" = jcc32 ]; then flags='-C llvm-args=-x86-branches-within-32B-boundaries'; fi
        (cd "$W/$mode" && RUSTFLAGS="$flags" cargo build --target-dir "target/$b" \
          --release --locked --features par-fused,worker-kernel-stack,split-flatq --bin "rank_$mode")
        exe="$W/$mode/target/$b/release/rank_$mode"
        taskset -c 2 "$exe" >"$W/$mode-$b.tsv" 2>"$W/$mode-$b.txt"
        if [ "$mode" = micro ]; then taskset -c 2 "$exe" check; fi
    done
done
python3 "$P/predict.py"
python3 "$P/score.py"
```

Both scripts score the frozen files in [results](results/). Reproduction
writes elsewhere to preserve the original evidence. The source generator
expects a new directory or its own marked export. All validation, scratch
and link accesses added by the probe use safe Rust. The source prototype
needs separate review of the changed inputs to existing unsafe code.

**A1 passed the exploratory gate.** Held-out ratios 0.9500 and 0.9519,
full worker ratios 0.9293 and 0.9405. See the [notebook](../../../docs/journal/2026-12-20-astra-codesign.md)
for the price comparison, noise and transfer limits. Local machine was a
Xeon Platinum 8573C VM, four-core quota, CPU 2, Rust 1.90.0.

## A1 replication with the repository compiler

Before any physical transfer, repeat the original 11 training pairs
and 15 worker pairs per build, with the same worker code, thread,
pricing formula, holdout, oracle and two gates. Rust **1.99.1** with the
pinned `rust-toolchain.toml` is the only compiler for the new comparison.
Keep the first results under `results/` unchanged. Store the replication
under `results/rust-1.99.1/`. The pinned estimates supersede the earlier
estimates for the physical registration regardless of the direction of
any shift. Report differences in percentage points separately for each
arm pair and estimator. Do not tune a variant against either series.

Use a new export as above on the pinned toolchain. Set `R` to a new
results directory. `census.py "$W/stack" "$R"` writes the reference
counts there. Save `rustc -vV` and `cargo -V`. For the two micro builds
write stdout to `$R/micro-$b.tsv`, then freeze
`python3 "$P/predict.py" "$R" > "$R/prediction.json"` before running
`check` over all 233 blocks or timing either worker. Record the full
checks in `arena-$b.txt`, worker stdout in `worker-$b.tsv`, and stderr
in `worker-$b.txt` in that directory. Run
`python3 "$P/score.py" "$R" > "$R/worker.json"`. The estimate uses
only training prices. The paid held-out worker checks its transfer.

**The 1.99.1 replication passed.** [Training price](results/rust-1.99.1/prediction.json)
frozen at `55b48ede5fa32f5be0ef3c8730ac4007559ab5cb`. Held-out ratios
0.9498 and 0.9220, [all workers](results/rust-1.99.1/worker.json) 0.9818
and 0.9382. Run `python3 -B "$P/residuals.py"` for changes from the
original series, pair order and the split of each measured median round.
The journal records the estimation uncertainty. Only this pinned
calibration is used in the i9 experiment.
