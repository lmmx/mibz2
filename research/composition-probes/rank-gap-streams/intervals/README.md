# Whole literal intervals from retained gaps

A second producer/consumer comparison within
`decoder-composition--rank-gap-streams`. Frozen before counting.
Use the same base, split front, Wikidata digest, 233 Open blocks,
first 117 for training, 116 held out and two code layouts as A1.
Use Rust 1.99.1 throughout.

## Contract

The split front knows domain and image gaps in retained coordinates.
An absolute row v outside the primary is **eligible** if v, u = LF(v)
and w = FL(v) all occupy thin gaps. Intersect those three masks and
cut at every L-run or F-bucket boundary. Within each resulting interval
the two emitted bytes are constant, destinations u are consecutive
and w values are consecutive entries of the same occurrence queue.
The producer can emit a single two-byte descriptor and two cursors.
The wiring consumer copies from one queue to one dense destination.
A row eliminated as v shortens the tour by one. Its predecessor u
survives, emitting both letters, so output length and CRC work remain.

For threshold k, let H contain every such interval of length ≥ k.
**B1** admits a whole interval in H when none of its predecessors
belongs to H. This suffices for independence even across a block seam.
**B2** splits instead at predecessors in H, then drops fragments below k.
Both rules require the length *after* all safety cuts. Test k in
2, 3, 4, 6, 8, 12, 16. Never use an alternating tour, learned classifier
or hidden selection index. No auxiliary data beyond per-block scratch.
H alone bounds the removable mass before the conflict test.

## Boundaries and decision rule

* `frontier.py evidence` on W3, W3 overstore, W3 branchless,
  literal-pair, thin-run, longer runs, retained coordinates and skip-row,
  plus `dead-ends.tsv` rows 139–140. Different contracts there include
  doubling every pair and running another elimination on the thin set.
  The [prior literal scatter](../../../../docs/journal/2026-12-19-atlas-oracle.md)
  costs 1.94 ns per removed row flat, 2.22 streaming. Those prices are
  references for the old distribution. Never apply them as measured
  prices to longer bursts.
* Check Lean definitions against independent small columns, then count
  all 233, including H, accepted groups, eliminated rows, fragments
  and symbol pairs. Give no credit for cheaper spelling, CRC, unchanged
  induction or for work preceding the handoff. Compute even the
  zero-extra-cost ceiling via the planner. Compare the prior Rank-3
  screen of 25% coverage, but allow smaller contributions to the stack.
  Stop if less than 1 ms remains on ×4 even with free construction.
* For each surviving form take the k with greatest **training** row
  coverage among thresholds with mean width ≥ 3 (ties to larger k).
  A separate upper screen can credit free selection, free compression
  of output ranks and unchanged cost of the non-deleted rows, but must
  include the new scatter price. Require ≤ 0.50 times the saved CPU
  and ≥ 1 ms projected wall saving before attempting the full builder.
  Price any new primitive with 11 alternating training pairs per build.
  Freeze the full prediction before an exact all-block kernel.
* A full comparison pays all changed costs from the front through
  spelling, including production of all flags, prefix and descriptor
  tables, rank changes, code space, fallback and queue writes. Keep for
  an opt-in prototype only on 233/233 equivalence and held-out paid gain
  ≥ 1% in both builds in 15 alternating worker pairs. Report all sets,
  order and any miss over two points. Two hours of local exploration,
  no workstation spend under this protocol. A physical comparison needs
  its own frozen registration and review.

### Scatter screen for the surviving k = 2 cuts

Use a generous interface. A training descriptor is just the destination
index and a combined width/code word. The source ranks already form
one packed stream in v order. Pair IDs, relocated ranks, masks and
ordinary wiring repair all cost zero in this screen. None would be free
in an actual decoder. Time two new write kernels against a calibration
of the actual `wire_fwd_flatq_u16_avx2` call on the same training blocks.
The first writes exactly w words. The second writes 16 on every call,
with 16 spare words per byte bucket. Within each bucket, LF destinations
increase. Later groups repair earlier overstores at selected rows.
Ordinary wiring must subsequently fill surviving unselected slots.
The width-16 arm gives guards free space in the cache model.

Time 11 alternating pairs of exact-width and padded writes after warmup
per build and cut. Measure eleven wire calibrations per build against
Rust 1.99.1 A1, normalise through the #3772 0.65 wiring price, and
scale by the number of groups. Use the lower estimated charge as an
optimistic gate for each form. Charge the #3772 0.80 chase price, cancel
all implicit pass-1 and spell/settle relief, and retain wiring's normal
m and band terms. Check every written target against direct contraction.
Before the all-233 scatter, freeze the per-group projections for all four
combinations per build. Time the same 11-pair test on all and held-out
blocks for the transfer check. The 1.94 and 2.22 ns historical W3 rates
are comparators only. A failure with free selection stops this form.

### Reproduction and disposition

Run from the repository root after A1's pinned stack export. `S` is the
absolute path to that stack. `W` is a new disposable directory outside
the checkout. Use the pinned toolchains. For fresh result files run in
a disposable clone. The files here preserve all 11 observations in each
cell.

```sh
P=research/composition-probes/rank-gap-streams/intervals
R="$P/results"
(cd research/lean-bwt && lake build)
python3 -B "$P/check.py" "$S" "$R"
python3 -B "$P/ceiling.py" > "$R/ceiling.json"
python3 -B "$P/calibrate.py" "$W/calibration"
bash "$P/build.sh" "$S" "$W"
for b in default jcc32; do
    flags=
    if [ "$b" = jcc32 ]; then flags='-C llvm-args=-x86-branches-within-32B-boundaries'; fi
    (cd "$W/calibration" && RUSTFLAGS="$flags" cargo build --target-dir "target/$b" \
        --release --locked --features par-fused,worker-kernel-stack,split-flatq --bin rank_worker)
    taskset -c 2 "$W/calibration/target/$b/release/rank_worker" > "$R/wire-$b.tsv"
    taskset -c 2 "$W/interval-$b" training > "$R/training-$b.tsv"
done
python3 -B "$P/quote.py" training > "$R/training.json"
# Freeze here before the second phase.
for part in all held; do
    for b in default jcc32; do
        taskset -c 2 "$W/interval-$b" "$part" > "$R/$part-$b.tsv"
    done
    python3 -B "$P/quote.py" "$part" > "$R/$part.json"
done
```

**STOP** on insufficient coverage. See [the notebook](../../../../docs/journal/2026-12-20-astra-codesign.md)
for the price residual and the [matched cells](results/all.json). Payload
of the ticket, queue and live destination slices peaks at 1,001,760
bytes B1 or 1,006,464 B2. This excludes producer state, the per-test
oracle and inactive capacity. Persistent decoder bytes are zero.
