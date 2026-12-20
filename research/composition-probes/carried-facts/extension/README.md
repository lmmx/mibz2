# Five alternatives after the branch audit

Frozen before counting. Same split-worker pin, panel, compiler,
layouts, control and unit conventions as the [first screen](../README.md).
These five fill the places of I1, I2, I3, P1 and R2 in a 24-entry
comparison of less explored mechanisms. Preserve the original 24,
including the five precedents, in the 29-entry ledger. W1 and R1
remain the only decoder comparisons. Use the matched #3780 control
arm of #3786 to translate paper estimates. Do not fit any rates to
W1 or R1 outcomes.

## Changed producers and actual consumers

* **P4. A sparse checkpoint on thick strips.** Capture the current
  number of thin records only when emitting a thick strip. Its 20 bits
  fit across spare high bits of the original position and the local
  thin rank. In postprocessing the total number of retained rows before
  the strip is its position less preceding thick mass. Keep the last
  thin index certified at or before the next 65,536 boundary, or the
  full length for the last suffix. The first pass streams up to that
  index without re-estimating a safe record count every burst. Resume
  the old check to straddle the boundary. Snapshot the 256 cursors
  and retain the original width-16 stores and guards. A primary
  insertion keeps the old loop. Count the control and new dispatches,
  including tails and exact boundary landings, and charge every
  checkpoint even if it cannot extend a burst.
* **I4. Make 16 an exact bit boundary.** Give every nonempty flat
  word of length n below 8,191 a length field of n−1. Offset zero
  would collide with the empty word for byte zero. Start the atom
  table at one and reserve one extra byte of tape. Keep value 8,191
  as escape. The splice can ask whether the OR of the two packed
  words is below 2²³ to check both inline lengths at once. For an
  accepted pair the encoded result length is the sum of the fields
  plus one. Keep the capacity test, decode the bias in the second
  store address and on every read by the general and seal paths.
  Do not credit a branch miss for a change of encoding. The hot
  versus cold outcomes are identical. Compare with the older use
  of a length-minus-one field on finished edges in NSPC.
* **W4. Prove an entire byte queue is a ramp.** Split MTF carries
  the first retained position and last end for each active byte.
  Their difference equals the thin count exactly when the stable
  queue has no hole. Test after finalization. A primary insertion
  keeps the ordinary path. Allocate no slots and issue no pass-1
  writes for certified bytes. Wiring generates their values by
  adding rank to the first position. Charge a test on every record
  and band and the costs of producing the endpoints and emitting the
  ramp. Keep placement and code work. The proof applies per byte,
  independently of whether its first-return labels coincide.
* **V5. Take the first singleton per anchor window.** Divide the m
  destinations into 96 disjoint windows by floor(96d/m). Reserve
  the primary's window for the ordinary primary anchor. On receiving
  a width-one band for an unclaimed window, wiring publishes its
  labelled edge in the initial-state array and writes the stop marker
  directly into the destination. Record the anchor position for
  restoration. All other edges use the old writes. Seed missing
  windows at their lower bounds in the ordinary way. Start at the
  primary window. The chosen order changes segment sizes, so any
  eventual comparison must charge the changed chase and spelling.
  The screen grants unchanged later costs. It cannot assume a gain
  from new anchor spacing. Price reciprocal window indexing, probes,
  claimed state, recovery and the skipped gathers and overwrites.
* **R4. Defer only the table remainder.** On the first of two calls
  with a successful clean fold keep its normal reduction, its four
  raw carry bytes, its commitment point and its scheduling. Leave
  the final 1–64 bytes of the committed clean region pending in the
  output buffer. Pass a small offset and the CRC *before* this tail
  to the next call. Prepend these untouched bytes to the next CRC
  input. The quartet filter has already checked the seam on both
  sides of the old endpoint, so rescanning it cannot add a hit.
  A second clean fold absorbs either zero or 64 more bytes into the
  vector path. Its shorter or longer table tail is still owed. On
  a hit, short input, deferral or refusal, flush or restore the
  pending CRC before the ordinary action. Pair non-overlapping calls
  from index zero, never defer the final call. No unreduced lane
  state crosses a call. No reuse of pre-hit CRC on a dirty tile.

## Prices

Quote a free modeled ceiling and then debit both ends, keeping all
other stages and guards. Use the old split-wire coefficients, measured
scalar and address costs, and existing planner primitives. Use the
same quarter-cycle independent issue and one-cycle dependent counter
allowances as in [the screen](../prices.md). For P4 give every loop
dispatch and slow-path check a full miss in the ceiling, one cycle in
the paid case. For I4 give each executed length comparison a full
cycle free, charge the aggregate OR, comparison, length arithmetic
and extra atom work on the paid path. For W4 cap savings by the
affected records and row work. For V5 grant cold L3 to each skipped
anchor load for the ceiling and use the actual mean chase price in the
paid case. Grant no reduction of rank hops.

R4 requires the price of an isolated `crc::update` for each length
1..64. Build the unchanged table routine with Rust 1.99.1 from the
pin. Use independent synthetic bytes, carry the accumulator from one
call to the next, warm once and take 11 rotated, alternating rounds on
CPU 2. Price both original remainders and the combined one, charging
the extra complete vector at the fused scan rate. Use the same L1
dependency normalization as in the first screen. Pay for each offset
and decision. A pair with no second clean path earns no prefix credit.
Do not use any timing of the reserved decoder blocks for calibration.

## Reproduce the counts and the new primitive

Run from the checkout root with Lean built and the compiler selected
by rust-toolchain.toml. Use a fresh work directory outside the checkout.

```sh
dir=research/composition-probes/carried-facts/extension
python3 -B "$dir/observe.py" "$work/count" --full
python3 -B "$dir/primitive.py" "$work/unit" --cpu 2
```

The small check spans six event families (tags 14–19), including
insertions, exact and split fences, every remainder pair, escape
words and boundary windows. For V5 the Rust multiplier
ceil(96 × 2⁴⁰ / m) introduces less than m / 2⁴⁰ error before
rounding down. Since m² < 2⁴⁰ this is less than 1/m, the smallest
possible nonzero distance up to the next integer. Products fit u64.
Lean uses the quotient directly. P4 reconstructs each sparse cut
independently by merging the two streams. Skipping coincident cuts is
safe because both ordinals are identical, but their production is
still charged. Sixteen saved ordinals suffice under the existing
900,000-row guard. A set bit represents a cut just *after* that thin
record. No timing uses the trace collector.

The [Lean definitions](../../../lean-bwt/LeanBwt/AdditionalFacts.lean)
also prove the I4 field test, W4 ramp condition and R4 byte conservation.
The first full extraction rejected a duplicate TSV name for tape bytes
and CRC tails. The collector now checks name uniqueness and equality
of all 91 original columns on every block. The successful rerun wrote
[243 columns](results/counts.tsv) with SHA-256
`e25cb89f5cd050298f873b19bb6f816eda5bdc05b12723176b6803ea47ce7dd2`.

## Reproduce the ledger

```sh
python3 -B "$dir/ledger.py" --check
```

Use the published timing TSVs for this check. Without the switch the
command regenerates the files with the local inputs and emits the
journal table. The script reconstructs the original 24 operation
ledgers, verifies that every paid delta survives translation to the
matched control, and prices the five new ones in the same planner.
[All terms by build](results/ledger.json) and [ranked table](results/ranking.tsv).
The free ceilings are upper bounds in this specified cost model. A
primitive priced at its average is not a machine-independent bound.
For example the I4 short-circuit comparison count describes the source
condition. If LLVM already combines two tests, the real available
budget is lower. Similarly, W4 earns average row and record rates
on the small number of eligible records. It keeps band dispatch.
For V5 the main cost of the new mask and state lies in probes and
anchor recovery. There is no assumed saving from order or locality.

Each table price includes the loop, index and call on synthetic bytes.
One 8 KiB circular working set supplies all lengths, with an extra
64 readable bytes. The timed calls carry the accumulator. A separate
bytewise calculation checks 65 offsets per length, and the two layouts
and eleven rounds must agree on each 65,536-call digest. Exchange
rates use the original dependency chain measurements, so the conversion
is a scenario with cross-machine and layout uncertainty. No claim of
a measured i9 table cost. A failed pair receives no credit for either
table update. A successful pair still pays a reduction on both calls.

[The savings figure](results/savings.svg) joins the free ceiling to
the paid change in wall ms for the default build. Run
`python3 -B "$dir/plot.py" --check` after checking the ledger.
Without the switch it regenerates the file. The difference includes
both the operation charges and any change from the optimistic to
the paid credit. It is not a constructor measurement.
