# Proposal: a performance model for mibz2, reconstructed from its releases

*17 December 2026. A proposal from a discussion with Louis. Nothing here is registered, claimed or
queued, and no rule or gate changes.*

**The proposal.** Perf counters and ablations shaped mibz2's design, but the code mostly records
the design and not what was learned. Write that knowledge down as a *performance model*: the
relations between the permutation's quantities, the memory they occupy and the machine. Rebuild it
from the releases and the rejected ideas, then test whether it could have judged each idea before
it was built. If it can, new ideas get a dry run.

**The first step is small:** six releases, one Wikidata file, counts only ([§6](#6-the-first-step)).

## 1. The problem

O notation does not separate the designs that matter here. Keeping 13% of a block's rows or 3% is
O(n) either way, but the tables differ by a factor of four and the walk makes a quarter of the
dependent loads. What decides between them is cache residency, how many loads are in flight, how
predictable the branches are, and who first touches a page.

That knowledge was earned by measurement and then scattered:

- **Some is in the code.** `src/open/outq.rs` says that the thin queues live in `out` because the
  walk is about to write those lines, and that the same chunks in a buffer of their own lost the
  gain.
- **Some is in the code without its reason.** `LIMIT = 16` is recorded as the arm that was
  measured, not why 16 wins.
- **Most is in the journal, the probes and `frontier/dead-ends.tsv`,** away from the code it
  protects.

So a reader has to reconstruct it by profiling. Traces from an agent (Neon) working on the decoder
show the effect. They reason about the right quantities: retained rows, strips, distinct words
against bands, word lengths, the growth of intervals under composition. Several of the ideas they
reach had already been tried in some form:

| Idea in the traces | Nearest earlier result |
|---|---|
| Compose the map by interval doubling | [Construction and walk at least 6× slower than Open](../../research/composition-probes/move-band-squaring/README.md) |
| Return to a single interval | [176 µs of walk saved per block, 6,163 µs of construction added](../../research/synthesis/fused-interval-cut/README.md) |
| Rank queries instead of edges | [About four chained loads a step against one](../team/research-charter/FRONTIER.md) |
| Shuffle only the top 16 MTF positions | [3.4× the branch mispredictions](../../research/composition-probes/compound-mtf-collective-front/README.md) |
| More pool workers through SMT | "Lost in #3296" (`src/placed/contiguous.rs`) |

These are the nearest tested versions, not always the same design. The traces do not say whether
their author had read the records or found the same facts by running the code.

## 2. What is being named

- **The design** is which algorithm runs, in what order, storing what.
- **The performance model** is why that design is a good one on a given machine. The design is
  contingent on it: if the machine changes, the code stays correct but may no longer be justified.

The quantities in the model belong to both sides at once. The retained-row count `m` is the size of
the section that Open returns to, and it also sets the queue's bytes, the edge table's bytes and
the number of dependent loads. Choosing the section *is* choosing the footprint, which is why
separating "the algorithm" from "the cost" loses the point.

This continues [PROOF-PROGRAMME §5.9](../team/research-charter/PROOF-PROGRAMME.md#59-cost-theorems-beside-correctness-theorems),
written at Louis's direction that "cost is just as important as correctness". That section asks for
a bound on each route's cost in measurable block statistics θ and a machine term, and records that
no θ had been chosen. This proposal is a way to choose θ: take the quantities that explain the
releases and the dead ends.

## 3. How to state it formally

| Layer | Example, for Open | Status it can have |
|---|---|---|
| 1. Quantities | `m` retained rows, `H` thick strips, `σ` distinct bytes | Defined, counted exactly |
| 2. Relations between them | bands ≤ 3`H` + `σ` ([proof](2026-11-18-open-return/proof.md)) | Proved, and asserted in `src/open/checks.rs` |
| 3. What the program does to memory | 4`m` bytes of edges when a link fits one word; about `m` dependent loads, split over the walk's lanes | Proved about a version of the program that returns its counts (a cost semantics) |
| 4. The machine | Cache sizes, line size, loads in flight, workers sharing the L3 | Assumed, as parameters |
| 5. Consequences | If `W` workers' scratch exceeds the L3, each worker slows | Derived from 2–4 |
| 6. Prices | ns a strip, ns a dependent step | Measured, with machine, build and commit |

The result is always conditional: *if* the machine behaves as layer 4 says, *then* layer 5 follows.
It is never a proof of speed. Layer 6 also tests layers 4 and 5: the model names the counter that
should move, and it is wrong if that counter does not, even when the program gets faster.

Two terms need care:

- **Whether a saving reaches the wall depends on the whole system.** The same kind of walk saving
  reached it at κ ≈ 0.01 behind the serial scanner and at
  [0.107 [0.098, 0.110]](../../frontier/deltas/2026-12-08-interval-cut-real-pool-kappa-result.md) in
  the real pool. Nine busy workers predict 1/9 ≈ 0.111. So κ is near zero off the bottleneck and
  about 1/W when the workers are the bottleneck, and it must be derived again when that moves.
- **Some effects belong to neither the program nor the model.** Branch alignment alone moved
  unchanged code by [8.5%](../../frontier/deltas/2026-12-17-deferred-tour-writer-cost.md) and
  reversed two apparent wins. A predicted gain of a few per cent is not a prediction.

## 4. A worked example

The single-interval idea restricts Open's retained rows to one interval. Its
[counts](../../research/synthesis/fused-interval-cut/README.md), per block:

| | Open | Single interval | Change |
|---|--:|--:|--:|
| Retained rows | 114,000 | 27,400 | −86,600 |
| Thick strips | 3,240 | 49,300 | +46,060 |

Prices can be taken from a separate measurement, the
[0.5.33-candidate stage table](../../research/composition-probes/qbase-wall-budget/README.md): induction at 0.34 ns and
the tour's chase at 0.16 ns an output byte. For a block of 900,000 bytes that is about 94 ns a strip
and 1.3 ns a retained row.

| Per block | Saved on the walk | Added to construction | Ratio |
|---|--:|--:|--:|
| Predicted from the counts and those prices | 109 µs | 4,350 µs | 40 to 1 |
| Measured | 176 µs | 6,163 µs | 35 to 1 |

Two counts and two prices reject the idea without building its walk. This is an illustration and
not a validation: the prices were measured after the experiment, in a separate run of a later build,
the per-strip price carries induction's fixed costs, and one case proves nothing. The margin is
what makes it useful. The estimate could be wrong by a factor of ten and reach the same verdict.

The example also corrects an easy mistake. Cutting retained rows by 76% took the edge table from
about 456 KB to 110 KB, yet the walk saved only 16.5%. "It now fits in L2" was not worth much by
itself here, because the four-lane walk already hides most of each load's latency. A model that
has cache capacity but not loads in flight would have overpriced the idea.

## 5. What the releases show

The archive holds 45 releases timed on the same i9-10900K with the same Wikidata file, each in a
paired run against the release before it. [`releases.py`](2026-12-17-performance-model-proposal/releases.py)
reduces them to [`releases.tsv`](2026-12-17-performance-model-proposal/releases.tsv). They cover the
streaming reader only.

At 10 threads, 0.2.4 to 0.5.33 took the median wall from 165 to 43 ms and CPU time from 1,092 to
295 ms. The progress came in steps:

| Threads | Faster | No clear change | Slower |
|--:|--:|--:|--:|
| 1 | 8 | 35 | 2 |
| 4 | 10 | 34 | 1 |
| 8 | 20 | 24 | 1 |
| 10 | 17 | 27 | 1 |
| 20 | 15 | 29 | 1 |

Each cell is read from its own 95% interval with no correction for 225 cells, so a few of the small
steps will be noise. The steps fall at different thread counts, and wall and CPU can part company.
That is what makes the history a useful test: almost any model fits a smooth decline, but few
explain why a release helped at four threads and nowhere else.

## 6. The first step

Six releases, chosen because each isolates a different term. Ratios are to the release before.

| Release | What changed | What the model has to explain |
|---|---|---|
| 0.5.1 | Worker plan at 10 threads and more; kernels unchanged | At 10 threads wall 0.927, CPU 1.104 |
| 0.5.10 | Open's scratch a worker, 4,236 to 1,200 KiB | 0.941 at 8 and 0.922 at 10 threads, and an unexpected 0.956 at 1, where Open did not run |
| 0.5.22 | AVX2 RLE1 undo made the default | No clear change at any of the five counts |
| 0.5.23 | Open's walk in four lanes | 0.888 at 8 and 0.892 at 10 threads, nothing clear at 1 or 4 |
| 0.5.26 | Three lazy workers at four threads on four cores | 0.669 at 4 threads, nothing clear elsewhere |
| 0.5.28 | One thread picks a kernel for each block | 0.740 at 1 thread, nothing clear elsewhere |

1. **Count,** for each release on the same file: retained rows, strips, table and scratch bytes,
   dependent loads and chains, workers, and which kernel each block takes. Nothing is timed.
2. **Write the model's prediction** for each release and thread count: faster, slower or no clear
   change. Commit it before comparing.
3. **Compare** with `releases.tsv`. These outcomes are already known, so this step can only show
   that the model is inadequate. It cannot validate it.

**Stop here** if one small model cannot account for the six, or needs a special term for each.

## 7. The real test

If the first step survives, replay the history in order. At each point the model may use only what
had been recorded by then, and has to say whether the next idea would pay.

- **The gains** are the releases that moved, in the streaming series and in the whole-output runs
  (`bench/release-decode-parallel/`), which §5 leaves out.
- **The failures** are the 174 entries in `frontier/dead-ends.tsv`. They matter most, since shipped
  releases are mostly the ideas that worked. They need sorting first: some were measured on a VM,
  and some stopped for reasons other than speed.

Report two numbers separately: the dead ends it would have stopped, and the real gains it would
have wrongly refused. The second weighs more. A model that had vetoed Open would have cost more
than every dead end it saved.

There is some reason for hope. The [moonshot scorer](../../bench/moonshot/README.md) put nine of
nine pairs in the i9's order on its held-out check, though its notes say that its magnitudes are
not reliable. The bar is therefore ranking and refusal, not milliseconds.

**A forward test is also available.** [Idea 4 of the 17 December list](2026-12-17-neon-moonshots.md)
removes 38.7% of Wikidata's retained rows without adding strips, and halves each edge to 16 bits so
that the table fits in L2. At 1.3–2.0 ns a row, the rows alone are worth about 50–80 µs of a block's
1,800 µs, or 3–4%. Any larger gain has to come from the smaller table or the fewer bands. Predicting
that before it is built would test exactly the term that §4 found weak.

## 8. Where it should live

In the program, beside the design that depends on it, and in a form that can fail:

- **Relations** as assertions, as the band bound already is.
- **Counts** as tests on fixed blocks, so that a change which doubles the strips is seen before it
  is timed.
- **Prices** as data with their machine, build and commit, treated as stale when the bottleneck
  moves.
- **Rejected alternatives** next to the choice that beat them.

How to write this in Rust is left open. Configuration structs, required trait constants and a
Halide-style separate schedule were discussed and not adopted. The first two record choices without
explaining them, and a schedule describes the design, not the reason for it.

## 9. Limits

- **New algorithms are out of reach.** Before Open there was no retained-row count to model. The
  model can judge variations on known quantities. Someone still has to find the next quantity.
- **One dataset.** The release series has one Wikidata file. Varying the data means running old
  releases on text and the other corpora.
- **One machine.** Cache size never varies. Worker count and block size are partial substitutes.
- **No cache counters** in the release rows: they hold time, CPU and peak memory. Any counter
  evidence has to come from separate runs.
- **Hindsight.** Whoever builds the model knows how the story ends, which is why §7 replays it in
  order and why the forward test matters.
- **A missing relation.** The open-return proof counts construction steps but does not usefully
  bound them by the number of strips. That is where the single-interval idea lost, so it is the
  first relation worth proving.

## 10. Related work

[A companion entry](2026-12-17-performance-described-by-a-program.md) reads seven later papers in detail
and draws out what this proposal should take from them.

- [Perl and Weihl, "Performance Assertion Checking"](https://doi.org/10.1145/168619.168630) (SOSP
  1993): expectations about performance, written down and checked against monitoring data.
- [Adams et al., "Learning to Optimize Halide with Tree Search and Random Programs"](https://doi.org/10.1145/3306346.3322967)
  (2019): a learned cost model that ranks schedules without running each one. Its programs are far
  more regular than an inverse BWT.
- Aggarwal and Vitter, "The Input/Output Complexity of Sorting and Related Problems" (CACM 31(9),
  1988): cost counted in block transfers. It has no term for loads in flight, which §4 needs.
