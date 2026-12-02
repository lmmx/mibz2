# CPU capacity is a conditional bound, not a fixed algorithmic work floor

The machine-capacity and scratch-cliff findings together distinguish two costs that the capacity note sometimes calls the same thing: executed work and time scheduled on a CPU. The 10 GB/s target still requires a large reduction in CPU time on the pinned ten-core contract. It does not require an equal reduction in instructions, and the reference run's CPU time is not a lower bound for every reorganisation of that computation.

This is an append-only qualification of [the capacity note](../2026-12-02-explore-machine-capacity/README.md) and [the scratch synthesis](../2026-12-02-synthesis-segmented-scratch-cliff/README.md). Their observations and frozen verdicts remain. The question was resolved by reading existing raw rows; no new timing, build, adoption verdict or claim is introduced.

## What the bound actually preserves

For a run confined to ten schedulable CPUs without SMT siblings, let `U` be its process CPU seconds and `T` its elapsed seconds. Then `U <= 10 T`, so `T >= U/10`. This applies to each run using that run's own `U`. Applying a reference value `U_ref` to every candidate additionally assumes `U_candidate >= U_ref`.

Cold recomputation from `9b1d9dc2` gives the pinned Wikidata x4 eight-worker reference `T = 174.95 ms`, `U = 1524.65 ms`, and `U/(10T) = 0.871478`. Thus **152.465 ms and 12.8522% wall headroom are correct for unchanged CPU demand**. They are not an architecture-independent limit on pooling, fusion, admission, placement or a different memory layout. Those changes can affect CPU demand through synchronisation, locality, allocator activity, spin, memory stalls or clocks even when they preserve the mathematical operation. Conversely, a lower CPU total need not improve wall time when it increases a serial bottleneck.

The same archived pinned input already has `U = 1465.4 ms` with six workers, `1483.4 ms` with seven, and `1617.45 ms` with nine workers/window 36. These are different observed demand values, not interchangeable estimates of an invariant. Six workers have less CPU demand but worse wall (`214.6 ms`). Nothing here demonstrates an implementation faster than the eight-worker reference.

For exactly `838,800,784` decoded bytes at 10 GB/s, target wall is `83.8800784 ms`. On the same ten-CPU, no-SMT contract, candidate CPU must be at most `838.800784 ms`: **44.984% below reference CPU time** at perfect utilisation. This necessary budget survives. It can be met by reducing operations, improving their effective execution rate, or both. It is not evidence that 45% of instructions must disappear. SMT and changed resource budgets require a separately stated contract.

## The scratch rows separate CPU time from instruction work

Independent paired geometric means and 95% t intervals over 16 order-balanced rounds of `485aec45`:

| Cell | Process CPU head/base [95% CI] | Retired instructions head/base [95% CI] | Wall head/base |
|---|---|---|---|
| text/8 | 0.936963 [0.923013, 0.951123] | 1.021893 [1.016853, 1.026959] | 0.924711 |
| pattern/8 | 0.898561 [0.886743, 0.910536] | 1.099738 [1.094495, 1.105005] | 0.890683 |
| records/8 | 0.976453 [0.968367, 0.984606] | 1.006253 [1.005456, 1.007050] | 1.001203 |
| random/8 | 0.978556 [0.967712, 0.989522] | 1.002592 [1.001673, 1.003511] | 0.997489 |

All four show lower CPU time despite more retired instructions. Inherited perf task-clock and cycles corroborate the direction; the script retains their intervals too. This is a memory-layout/implementation comparison, **not proof that scheduling alone beats the fixed-demand floor**. Its corpus, scale, baseline and all-20-logical-CPU affinity differ from the pinned Wikidata capacity cell. No ratio is transferred between them. The old pattern/1 STOP is untouched.

The causal decomposition remains unknown: these rows do not identify how much of the improvement comes from allocator/page-fault cost, cache/TLB locality, clocks or other effects. In particular, multiplying saved resident pages by another corpus's cycles/page supplies a model, not a measured allocation-cost attribution. The observation needed here is narrower and directly measured: CPU seconds and retired instructions can move in opposite directions.

## Consequence for the existing composition work

The [scanner-composition control audit](../2026-12-02-scanner-composition-controls/README.md) found that one registered CPU-tax comparison actually used wall timers and that other comparisons changed buffering or the consumer. Adding an independent CPU timer to the same unmatched comparison would still not price the new architecture correctly.

Within the existing `decoder-composition-capability` and `pooled-division-equal-cores-i9` scopes, the next matched comparison should hold decoded output/consumer, actual CPU set, backend and buffering contract explicit, and measure both wall and process CPU per byte. Use the **candidate's** CPU demand for its capacity bound. Retired instructions plus cycles/clock and cache observations can distinguish less work from cheaper execution when those counters are available. Preserve the feature-on/off alternation requirement identified by the separate OpenCells price review; an instrumented phase sum does not replace this whole-process contract.

This leaves two legitimate architectural routes alongside algorithmic work removal: reduce contention/stall cost of existing operations, or increase effective utilisation. Their gains must be measured jointly rather than multiplied from different cells. No new experiment, run or adoption is authorised by this note.

## Reproduction and scope

`python3 docs/notebook/2026-12-02-capacity-bound-contract/verify.py --check` checks both archived tarball SHA-256 sidecars, reads 576 scratch and 648 pinned-capacity rows, and recomputes 128 scratch plus 72 capacity rows used here. It checks successful termination, paired output length/hash agreement, absence of perf multiplexing/control errors for the selected scratch rows, and the ten-CPU affinity/output size of the capacity rows. `summary.json` records full evidence commits and digests. It does not rerun libbzip2 or independently establish every validity condition of the original registrations.

Read at source master `7234284b`: `2026-12-02-explore-machine-capacity`, `2026-12-02-synthesise-segmented-scratch-cliff`, `2026-12-02-synthesise-scanner-composition-controls`, `2026-12-02-opencells-price-review`, and `frontier/surface.tsv`. The latter's separate scanner/walk/placement rows remain compatible with this conditional reading; no measured surface value changes.
