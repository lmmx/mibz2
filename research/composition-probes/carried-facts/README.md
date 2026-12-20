# Which facts should cross a decoder stage boundary?

Investigation `decoder-composition--carried-facts`. Frozen protocol, before
new counts or timings. See the [notebook](../../../docs/journal/2026-12-20-astra-codesign.md).

## Control and inputs

* Use Rust 1.99.1 (58cf8f9c3), locked release, plain and
  `-C llvm-args=-x86-branches-within-32B-boundaries`, on source
  `6efb039ecb2ed8d5ecc57b51a078aac3f16a36de` with
  `par-fused,worker-kernel-stack,split-flatq`. Keep all three features.
  A separate comparison covers direct retained-rank construction.
  Give this screen no credit for that change or for work in the control.
* Use the i9-10900K Wikidata level-9 input, SHA-256
  `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`,
  431 blocks. Count the entire 233-block Open population. Scale single-copy
  changes by four. The first 117 Open blocks in file order supply new prices.
  The final 116 are held out for new timing comparisons. Preserve the costs of
  other routes. No saving on the other 198 blocks without evidence.
* The measured #3772 10-thread stack baseline is 101.13 ms (102.13 aligned).
  Use the #3780 incremental estimate for split-flatq, giving a conditional
  control of 95.79 ms (96.79 aligned). Anchor the **change** from
  `research/cost-map/plan.py` at that control. If a physical measurement
  supersedes it, keep the original and show the new anchor separately.
  Full decode only, 838,800,784 output bytes, 83.88 ms target.

## Selection rule

1. Survey 24 producer/representation/consumer triples. Check each against the
   recorded obstructions and against interventions in the control. Define
   counts in Lean, check executable counts against small examples independently
   and reconcile the full census with existing counts. Include inversions that
   look unlikely. The held-out *counts* are public inputs to the predictions.
2. Record an optimistic ceiling with the proposed work removed for free,
   respecting eligible counts and upstream/downstream dependencies. Then price
   all new work, including representation construction, validation, fallback,
   memory and any deferred work. Distinguish calibrated prices, machine floors,
   and explicit scenarios. Use training microkernels only for a price which
   could affect the screen. A one-sided STOP price credits every possible
   saving but can omit work only in the candidate's favour.
3. Rank by paid default-build predicted wall for the complete decode. Identify
   inadmissible or dominated designs and retain their numbers. A challenger
   needs at least 1 ms oracle room, a paid forecast saving at least 1% of the
   default wall, an aligned forecast in the same direction, and a concrete
   way to preserve the full contract. Freeze the complete table **before**
   writing any challenger. Test at most the first two qualifying mechanisms,
   breaking ties by lower peak live memory then identifier. No refitting to
   improve a rank after seeing held-out timing.
4. Require exact kernel output on all 233 Open blocks including the marked row,
   orders, emitted bytes, lengths and CRCs as applicable. Compare against the
   prediction before any adjustment and explain misses over two percentage
   points. Time both orders after warm-up, up to 11 price rounds and 15 paired
   kernel and worker rounds per build, isolated on one CPU. Report medians,
   wins and aggregate ratios. Test the whole paid worker including skipped
   blocks, guards, fallbacks and scratch. A sign reversal on either held-out
   worker build, an unexplained contract failure or no credible whole-wall gain
   stops prototype work. No transfer claim from local time.
5. If earned, port behind a default-off feature under ordinary ownership.
   Require whole-file parity, malformed and truncation behaviour, the
   applicable Lean proofs, B5 and independent review. A physical run requires
   separate frozen registration, reviewed exact pins, green checks, queue
   authority and verified signal. Budget for this investigation up to 18
   hours here and zero physical seconds until registration. Stop any attempt
   which violates these conditions. Record attempts and scoped failures.

## Prior work and novelty

[Obstructions](sources/stops.tsv) refers to physical line numbers in
`frontier/dead-ends.tsv` at `9ebec124a36cfb0286d43742515f06863ea182af`.
The line ranges partition the entire file after its header. Recheck with
`python3 -B research/composition-probes/carried-facts/sources/check.py`.
A change of price, threshold, feature set or processor does not constitute
a new mechanism. At least 15 entries must specify a concrete producer
and consumer operation for which the searches found no prior design.
Record the closest counterexample, and downgrade the novelty classification
when the same operation is found under an earlier name.

## Reproduce the census

Use `lake build` in `research/lean-bwt` first. In the repository root,
with the pinned Rust toolchain and locked dependencies available, run

```sh
work=$(mktemp -d)
python3 -B research/composition-probes/carried-facts/census.py "$work" --full
```

The argument must be outside the checkout. `stage.py` exports the exact
pin, applies observation hooks there and builds an offline executable.
Omitting `--full` checks the synthetic traces and eleven small real bzip2
members. The full run also checks the input hash, all 431 block indices,
admission, bytes against Python bz2, worker CRCs and per-block identities
against the two prior censuses. Only integer counts are published.
`prices.bin` is disposable measurement input for just the first 117
Open blocks in the temporary directory. No decoder uses the measurement
files. There is no timing of the instrumented build.

Tags in [count.rs](count.rs) have the same order as in
[CarriedFacts.lean](../../lean-bwt/LeanBwt/CarriedFacts.lean). The TSV
starts with the block index and output length, then all fields in schema
order. A zero downstream of the split on a refused block means no event.

| Tag | Raw observations | Important check |
|---|---|---|
| 0–1 | Active coalesced selectors, canonical lengths including EOB, alphabet size and root mode | Drop unused selectors. Predecessors at distances 1 and 10 include other routes. |
| 2–3 | All complete fast entries and compact payload including repaired 256s, excluding EOB | Tail lookups emitting one value cannot certify a pair. |
| 4–5 | Final split records and retained ranks in stable byte order | Separate primary insertion from epoch bisection. |
| 6 | Initial prefix membership and seven pre-splice values per step | Both prefix widths agree with m. Completed contacts cover m and count exactly the surviving nodes. |
| 7–8 | Destinations, sources with ramp-end flags and one closed orbit from the primary | Reproduce each packed edge. Each destination and visit occurs once. Cache counts model the canonical order with cold four-way LRU, excluding other accesses and interleaving. |
| 9–10 | Actual page sizes and codes, widths, long-band bytes and multiplicities | Page codes equal the independently chased sequence. Long multiplicities sum to all LONG visits. |
| 11 | Actual pre-settlement bytes, default carry and preceding clean state | Reject a dirty final seam, including possible carry-only quartets. |
| 12 | Actual calls of PB6, length and surviving space to the output limit | Credit only calls with room for a rounded last vector. |
| 13 | Unfused historical evacuated suffix lengths, using only the old evacuation count to identify its start | Independent audit of missed counter increments. No price derives from this tag. |

The old `patch_wt.py` increments `long_spells` on a direct exit, on an
evacuated exit and on the outer checked tail. In the inner checked
remainder of `spell_evac_u16_no_settle`, the local is `cw` and the word
is `val`. That arm has no increment. Replaying the 256-code bounds on
each suffix finds precisely the 341 omissions in 30 blocks. For all 431
blocks `longs == long_spells + legacy_inner`. The independent 16/16 row
in `param-sweep-grid.tsv` gives the same total of 1,708,133. The extra
341 calls would cost just 0.0193 x4 core-ms at the 14.11 ns primitive.
Keep earlier prices and published results intact.

## Two ranked diagnostics

The frozen survey precedes any trial implementation. The owner's
request for testing the leaders is distinct from the paper threshold.
Only the top two by paid default-build wall receive diagnostic tests.
Use the temporary census directory, or a fresh directory, outside
the checkout. For W1 run the following serially.

```sh
dir=research/composition-probes/carried-facts/trials
python3 -B "$dir/build.py" "$work" W1 kernel --cpu 2
python3 -B "$dir/score.py" W1 kernel
python3 -B "$dir/decompose.py"
python3 -B "$dir/build.py" "$work" W1 worker --cpu 2
python3 -B "$dir/score.py" W1 worker
```

Both modes compile both layouts before taking samples. The kernel
times assignment and sealing and adds the wiring clock for W1.
Worker mode removes the inner clocks from the source. Both use
separate, recycled scratch for the two arms and include refusals.
The untimed pass compares every block to Python bz2, checks the
stored CRC through the worker, requires 233 fused completions and
checks the full mark, packing, words, edges and per-block counts.
Then each pair runs in file order, alternating which arm runs first.
Scores use all 15 pairs. Use `score.py KEY MODE --check` to verify
the published analysis without reacquiring timings. The arithmetic
for the W1 forecast miss follows the combined median pair in each
build. It apportions the forecast charge for epoch and classification
to sealing, with all other charges assigned to wiring.

For R1 substitute `R1` for `W1`, skip `decompose.py`, then run
`build.py "$work" R1 ablate --cpu 2` and `costs.py` in the same way.
R1 uses assignment, sealing, spelling and settlement as the combined
kernel. The extra four-way training panel first runs control, then
enables the dictionary, the markers and the conditional filter in
turn. It compares the affected clock to that of the preceding arm.
It has no influence on selection. The scalar tail, guard, early
exits, CRC reductions, allocation and recycling remain in the decoder.

The published R1 timings and ablation use the code at
`724592ea3b0d970e4ebe6922ca9eb3ed7e350693`. The postmeasurement
guard isolates the probe on a CAP=127 retry. Run
`python3 -B "$dir/retry.py" "$work" --cpu 2` for the forced late
refusals, in both layouts with no timing analysis. To verify the
updated paper walls alongside the original ones, use
`python3 -B research/composition-probes/carried-facts/anchor.py --check`.
This uses the measured #3780 control in the retained-rank readback.

## Expanded ledger

A [second search](sources/precedents.md) of 41,182 distinct historical
versions downgraded four of the provisional novelty labels. The
[extension](extension/README.md) preserves the original 24 predictions
and ranks five new handoffs alongside them. Run
`python3 -B research/composition-probes/carried-facts/extension/ledger.py --check`
to reproduce the [29 entries and focused 24](extension/results/ranking.tsv)
at the matched control time. The two diagnostic kernels were selected
on the original screen. They stayed first and second. All added
entries remain paper tests.

## W1 physical evidence

[Registration](../../../research/width-queue-transfer/README.md)
at `34437afd29b4fe785e1f1d16e3c95a9b0098ddad`.
Use only the complete matching archive. The original scoring program
sets the decision. The order, batch and leave-one-round-out results
are descriptive. The last removes each paired round once and reports
the smallest and largest resulting medians. No pair is removed from
the registered score. A change in the absolute wall time forecast
is decomposed as follows.

* Multiply the difference between the observed control median and
  the earlier matched baseline by the forecast ratio.
* At the observed control median, replace the forecast ratio with the
  measured median of within-round ratios.
* Replace that product with the measured trial median. This final term
  accounts for switching estimators.

All three terms are in ms. Their sum must equal observed trial median
minus the frozen predicted trial time. This is an accounting identity.
Without stage counters it does not identify the hardware cause.

The [decision](results/W1-i9.json) keeps the original ratios, CPU
and RSS. [Every pair](results/W1-pairs.tsv) records seconds, physical
position in the four-arm rotation and peak KiB. The [sensitivity
table](results/W1-splits.json) uses the same grid. Both archives
match their receipts. The first is partial, SHA-256
`15b71c23b1392902f5fff9ed15038b8c65dcbfca57ac54d95c558ed2022006c3`.
Use the exact history containing the registration to rerun the checks.

```sh
dir=research/composition-probes/carried-facts
end=a23046813fb8c4c80cf264d724e32cf6c2794c02
base=20261220T040318Z-34437afd29b4-batch-0001
git show "$end:bench-width-queue-i9/$base.tar.gz" > "$work/$base.tar.gz"
echo "5e0945e536383f5fc0c634dcb4e33358668561d91e8eb97cc800b8c9c9f2a9f0  $work/$base.tar.gz" | sha256sum -c -
python3 -B bench/cooperative.py --verify-bundle "$work/$base.tar.gz"
tar -xzf "$work/$base.tar.gz" -C "$work"
python3 -B "$dir/transfer.py" "$work/$base" --check
```

The last command checks the scorer, plan and cooperative verification
code against the registered commit. Use this research revision with
those files unchanged and both commits available locally. It rejects
the partial archive and any altered prediction.

## Coverage and transfer margins

[After the two results](margins/README.md), a separate count-only pass
reconciles the R1 grants and the groups actually visited by the vector
loop. [The break-even calculation](margins/residuals.py) applies the
unchanged unit prices to those counts and to W1's paired i9 result. It
does not refit prices or alter the original gate.

## Replay from the saved counts and timing samples

From the repository root on this revision, with Python 3.12+ and Git,
the following command verifies the full ranking, plot, local scores,
sensitivity calculations and both i9 decisions. It uses a temporary
directory and takes no samples.

```sh
python3 -B research/composition-probes/carried-facts/replay.py --evidence
```

Use a full clone with the history of `research/permutation-streams`
for the original stop register and the `evidence`, `research/retained-rank-i9`
and `research/width-queue-i9` branches for archive verification. On a
single-branch clone with the same remote, the necessary commits can be
fetched with `git fetch origin research/permutation-streams evidence research/retained-rank-i9 research/width-queue-i9`.
The script checks the registration and verifier sources at the exact
pins. It reads the archived toolchain and compares the partial batch
with its copy in the final bundle. It never substitutes the control of
one run for the other. Omitting `--evidence` leaves the physical results
as saved inputs and needs only the original stop register in addition
to this checkout. Regenerating the count tables from the corpus is a
separate operation described above.
