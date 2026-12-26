# Round 1, priced before any candidate

[34 proposals](results/prices/prices.md) · [cost terms](results/prices/ledger.json) ·
[full precision, controls and constraints](results/prices/rank.tsv) · [calculator](prices.py)

## What remains

The ground-up ledger put about 12.1 + 11.543 + 9.3 ns on the strip
boundary before variable elimination. On the front-produced route the
separate 12.1 is gone. The front itself got more expensive. Its cost
is held fixed here. The coordinate and build ratio in the
[front journal](../../../docs/journal/2026-12-23-front-writes-the-first-pass.md)
was 20.7/31.7. Applying it to 11.543 is a **transfer assumption**,
giving 7.54 ns/strip with the old rate as a high alternative. Count
9.3 ns per band × 1.096 bands/strip and that leaves **17.73**
ns/strip on a work basis comparable to the old 33. If also charging
3.76 ns per band of wiring separately, the sum reaches **21.85**.
Using the unscaled 11.543 instead gives 21.73 and 25.86 respectively.
The long surcharge, per-row wiring, puts, editing, chase, input, output
and memory effects are separate. The current-source results are the
[P0 counts](results/P0/parts.tsv), not an observation of those ns rates.

The denominator is 754,453 direct strips. Keep the older Program and
all bypasses unchanged. Take absolute counts where available at P0.
Extrapolate rates from the 117 training captures for other events.
Use steps for contact frequencies, strips for input geometry and
bands for edit and seal events. No cost credit for the held-out
distribution. No mechanism here gets the old 12.1 a second time.

## Prices and limits

- Use the repository [planner](../../cost-map/plan.py) with
  `10t_direct`, release 0.5.35, default layout. Its absolute 146.81 ms
  predates this front. Use only its 0.416265 wall-ms per ×1 core-ms
  and its 0.1641 overlap deduction on positive changes, also on
  single-stage changes for caution. No help on losses. A 1 ms net
  win requires 2.87 core-ms at ×1. A 41.88 ms win needs 120.37.
- The measured control is uncertain across builds and times. Anchor the
  objective to 838,800,784 B / 6.67 GB/s, **125.757 ms**. Historical
  `api_s` medians D 128.744 and J 128.7945 ms are from the candidate
  in the [#3940 receipt](../../../frontier/deltas/2026-12-25-front-ranks-adopt-readback.md),
  archive SHA-256 `c395d98d7e4c362421bf5bce50952fe64122189111de6e6ef8c00d0f1dd25ca8`.
  Select `corpus=wikidata-x4`, the ranks arm in each
  `runs-{default,jcc32}-10.jsonl`, 12 pairs each. Their process
  walls include work outside the requested API. The D and J columns
  show the same change on those two anchors. The model has no new J
  rates. Screen actual generated code separately in both layouts.
- Use [primitive prices](../../cost-map/results/i9-prices.json)
  in ns at 10 threads. A register-hoisted link decision costs 4.50
  before joins, a join 5.55 + 0.095 per payload byte, a long seal
  18.5 extra, an L1/L2 dependency 1.024/3.91, a multi-lane L2 hop
  1.33. Take the [release wiring estimate](../../cost-map/results/release-prices.json)
  of 0.294 ns per row overall less 3.76 per band to split it.
  The old 0.741 ms isolated walk bound is a **part** of the seal
  cost. Allocate it by terminal count. It never doubles the credit.
- Unmeasured arithmetic uses one tick at 4.881 GHz for a serial
  operation or a quarter tick for an issued operation amid other work.
  Extra probes use 55% L1 and 45% L2 plus three instructions.
  Approximate losses of early negatives in proportion to P3's search
  depth limits. Put 0.022 ns/B on hot copying, 0.045 as an optimistic
  saving. N4 grants 48% of coordinate/node cost for the rank staging,
  scatter and image traversal, 53% free. E7 needs two 16-byte
  publications, in exchange for no read-modify-write of distant
  neighbours, no absolute owner comparison and no bottom walk.
  Its 3.45 ns contact estimate grants a 23% link improvement before
  charging extra misses, A orientation, safety and growth. W1/W2
  credit two endpoint reads, comparisons, occasional pushes and the
  difference between the XMM and already shipped plain AVX2 filler.
  The vector credit (0.026 ns/row plus small span allowances) is an
  assumption and can vanish. Grant a minimum 0.08 ns/row even at
  the optimistic wire bound. The release table cannot price the
  exact post-front direct RLE route.
- Every other decimal, including the generous 6%/10% literal coverage
  in V2/V3, is a **design estimate**, never a fitted measurement.
  Pairs of removed and added work share terms only when they really
  execute in both. The sensitivity columns stress credits and charges
  by ±20% against one another. They are scenarios, not intervals.
  The ceiling grants free replacement of the listed opportunity.
  The ledger also gives the unattenuated ceiling. The 82.51 core-ms
  subtotal in the inputs prices nodes, links, flat joins and copied
  bytes, seal, wiring and the bare hop, with no RLE edit, page
  recording or unrelated stages. Even deleting that subtotal is
  only 28.71 ms by this model. Separate savings cannot just be added.

## Prior exclusions

Searched with `frontier.py evidence` on strip, gap, coordinate,
rank, endpoint, occurrence, terminal, one-sided, queue, AA band,
J(a,3), RLE1, chase and the specific stopped mechanisms at the P0 pin.
Use [dead-ends](../../../frontier/dead-ends.tsv) rows 247, 250–252,
271–272, 277–278, 283 and 292, and the [ground-up exclusions](../../../docs/journal/2026-12-22-ground-up-decoder.md).
New data on coverage and P1 geometry do not rescue a per-step virtual
strip test, a merge to find pure strips, or a new per-row ordering.
No build of those or of any of the six specifically closed paths.

[One-sided promises](../one-sided-promises/README.md) spent work
choosing the first arrival and still reconstructed sorted input. E7
asks whether initial names can be born at final ordinal positions
and a duplicated product can pay for discarding that construction
and the owner test together. [Cells](../../../src/cells.rs) uses a
read through the top. [Paired gaps](../paired-gap-endpoint/README.md)
maintains a matching and needs a release traversal. [Literal pruning](../open-prebuild-node-skip/README.md)
paid a merge. Each of those costs is absent from E7 for a specific
reason. Both writes and duplicate footprint are new liabilities.
For W1, the [interval edit](../../../frontier/deltas/2026-12-15-bwt-interval-rle1-tilecrc-spell.md)
already benefits from ordered y values, but rebuilds a filtered list
as the ranks are wired. The whole queue's order is stronger than
per-band ordering. This W1 label is local, unrelated to the historical
W1 width tickets. The [reference census](../seal-reference-census/README.md)
and the [overnight study](../../../docs/journal/2026-12-20-astra-overnight.md)
supply the other negative comparisons.

## Selection

**Build the best two**, W1 and E7. W1 is the most robust under
the adverse stress, E7 has the largest central gain and can eliminate
a whole order reconstruction and its 5×ns-word header. W2 and W3
spend the same AA saving as W1. N4 can isolate the cost of building
the initial order if E7's active representation fails. These are
options for a new priced round, not extra arms. The older 1% paper
gate for a different workload would stop all 34. The present question
asks for less fresh x4 time and two or three builds. Keep forecasts
small. The historical control variation exceeds the net predictions.

Regenerate with `python3 -B "$P/prices.py" "$W/round1"` to a new
directory and diff against `$P/results/prices`. Before each build
record the operational screen on the full paid boundary and the
forecast for both layouts. Use held-out blocks only after freezing.
