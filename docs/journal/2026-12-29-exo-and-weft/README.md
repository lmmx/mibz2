# Can one description of a BWT intermediate drive both Rust and the cost model?

**Origin** — ChatGPT Astra, Tuesday 29 December 2026, continuing the [11:55am London discussion](../2026-12-29-performance-interfaces/README.md). The two replies are preserved verbatim in [01-exo.md](01-exo.md) and [02-weft.md](02-weft.md). Louis subsequently relayed ChatGPT Dot’s suggestion to derive implementations and performance descriptions from the same account of ownership, consumers and lifetime. This note develops that suggestion for mibz2. See also the [upigz investigation](https://github.com/lmmx/upigz/tree/master/docs/journal/2026-12-29-exo-and-weft).

**Status** — Research proposals. All results below come from earlier work. No new implementation, proof or measurement accompanies this entry.

## First experiment — recover the handoff from move-to-front to Pass 1

The [0.5.38 and 0.5.39 account](../../site/blog/2026-12-26-using-what-the-last-stage-already-knew.md) gives us a useful test with a known answer. One decoder route wrote a two-byte record per run. Pass 1 read it and classified runs by length. The producer could instead classify a completed run immediately. In the streaming release, the saving reached wall time at one, two and four threads. At eight and ten threads the scanner set the pace.

That gives the experiment two questions. Can the same description derive both implementations? Can the model explain why a real reduction in work stopped reducing wall time? Treat this as a retrospective check. Reserve an unseen boundary for the prospective test.

### Describe the run once

| Fact to record | Use in a Rust implementation | Use in a performance interface |
|---|---|---|
| A completed run has a letter, length and position in the block | Give both routes the same input and order | Count run events independently of their layout |
| Pass 1 places short runs in per-letter queues and records long runs whole | Share the classification rule, including the 16-row boundary | Derive queue writes by class from the same run events |
| The consumer can accept a run as soon as it is complete | Choose direct delivery or a temporary list | Locate the earliest legal start of consumer work |
| A fallback may still need the record or its source | Retain it until the last possible read or prove how to recover it | Derive peak live storage and fallback work |
| The scanner and workers share a bounded supply of blocks | Keep admission and release points explicit | Reveal which worker savings can change ordered completion |

Use [Weft’s organisation of work](https://arxiv.org/html/2612.40002v1#S3) to decide which facts belong here. Logical availability, such as a run being complete, is separate from a worker being free to process it. A live object may have been evicted from cache. The first fact follows from the algorithm. The second needs a machine model or observation.

### Make the change a repeatable operation

Borrow the action, inspection and reference pattern from [Exo 2](https://arxiv.org/abs/2411.07211). Keep the pilot small enough to use two ordinary Rust templates.

1. **Reference** the production and consumption of a completed run by their roles. Preserve a mapping to the emitted code and trace stages after fusion.
2. **Inspect** the consumers, required order, storage availability and fallback reads. If another consumer needs the list, return the event that would lose its input. If a fact is unknown, report the missing fact.
3. **Act** by replacing the append and later replay with an immediate call to the same classification step. Produce both a Rust variant and a predicted sequence of logical accesses from this choice.

For a simple two-byte list with one write and one read per record, eliminating the list removes four logical bytes of traffic per record. Cache-line transfers, spills, queue traffic and runtime are separate predictions. Compare the predicted list accesses and queue order against an independently instrumented build. Merely dropping a region from an old trace misses changes to the interleaving of the remaining accesses.

### Prove the part worth reusing

Start with a Lean lemma over a stream of completed runs. Folding the classification step as runs arrive should give the same ordered queues and long-run records as folding it over the materialised list. Include the last pending run, lengths 16 and 17, empty input where applicable, and an interrupted producer. Model which partial effects are observable on failure. An equality for successful blocks alone cannot justify an earlier destructive write.

Use the [integrated Lean account](../2026-12-27-lean-bzip2-integrated.md) to locate the observation boundary. Track the link from a template to shipped Rust separately, following the [Anneal trial](../2026-12-19-anneal-trial.md). A proof about mathematical runs leaves layout, aliasing and generated code to check.

## Price the lifetime of a BWT intermediate

For the next boundary, use the tour’s spelling data. Compare private scratch, [borrowed unwritten output](../../site/blog/2026-12-22-unwritten-output-as-scratch-space.md) and delayed spelling where the final output address is unavailable. Record when the destination becomes known, the last use of each page, the full width touched by a store and the last point from which fallback is possible. In the historical example, a three-byte word written with a fourth surplus byte threatens the first live scratch byte. Keep that example as a counterexample to a check using only cursor advance.

[Weft §4.3, equation 8](https://arxiv.org/html/2612.40002v1#S4.SS3) compares preparation plus work per use. In the [Atlas](../../../frontier/atlas/README.md), identify the actual consumer of each prepared object. A tour consumed once by one worker has one such use even on a ten-worker host. Where uses have different prices, sum their individual costs. Charge discovery, materialisation, relocation and any dispatch test as well. If the count is known only after building the object, an oracle comparison can use it but an early selector must pay to obtain it.

Replay three progressively richer predictions on matched inputs.

1. Use only per-stage service and access counts.
2. Add the dependency order, consumer readiness and simultaneous live ranges derived from the plan.
3. Supply worker placement, block admission, outstanding requests and contention to an execution model. Recompute the consequences of changed completion times for the next block.

Score the difference in wall time between matched variants as well as the choice of winner. Keep target settings and withheld routes explicit. The [projectors’ limitations](../../../research/projectors/README.md#known-limits) include a 61% overestimate for the ten-worker Open walk. Use the Open/Lazy disagreement as a separate test of whether modelling exposed latency transfers. The reported halving of prediction error in the conversation remains unverified here.

## What would justify extending the library?

Keep a replayable transformation, its smallest rejected case, the predicted and observed effects, and the cost of adding the second route. Count new handwritten source, agent tokens, proof work, builds and workstation time separately. Include the effort spent maintaining the generator. Compare against a hand-written variant at the same correctness and evidence standard.

Expand only if a second boundary reuses a substantial check or derivation and reduces total effort without losing a known good choice. If every consumer needs its own model and bespoke generator, keep the useful lifetime checks as ordinary Rust research tools. If logical effects agree but performance diverges, inspect lowering first. The [V6 cost map](../2026-12-19-cost-map.md) records how initialisation outside the improved loop absorbed most of its gain.

## Sources for the archived replies

The replies retain the chat’s citation markers. The original [Exo paper](https://www.cs.cornell.edu/~yuka/pdf/exo_pldi2022_full.pdf), [design notes](https://github.com/exo-lang/exo/blob/main/docs/Design.md) and [Exo 2](https://arxiv.org/abs/2411.07211) cover the scheduling discussion. Related work includes [Finch](https://arxiv.org/abs/2404.16730), [Strymonas](https://arxiv.org/abs/2412.15768), [Fiat](https://www.cs.purdue.edu/homes/bendy/papers/Fiat/index.html) and [verified SSA rewrites in Lean](https://arxiv.org/abs/2407.03685). In [Weft](https://arxiv.org/html/2612.40002v1), see Table 1 for the four decisions, §3.2 for state visibility, §4.3 for the selection rule, §5.3 and Table 4 for source reuse, and §5.4 and Table 8 for the physical implementations. Weft counts source tokens. Our experiment would measure agent expenditure separately.
