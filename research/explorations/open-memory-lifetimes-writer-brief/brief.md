# One buffer, several lives: accounting for Open's memory

**Writer brief — ready for review, 10 December 2026. Do not publish.**

## The question and reader promise

Why is adding every named decoder buffer the wrong way to estimate memory, and why does a larger in-flight window not mean more active decoder workspaces?

Open reuses large allocations across phases: its construction arena becomes its link table, while retained-rank queues occupy the allocation that later becomes output. The useful accounting is the maximum of simultaneously live payloads, plus retained capacities and waiting outputs counted separately. This explains a concrete shipped architecture and gives the reader a reusable way to reason about pipeline memory. It does not announce a new reduction in RSS or a speedup.

Suggested title: **One buffer, several lives inside a decoder**. Suggested opening: “A decoder can give the same memory three names as a block moves through its stages. Counting all three as separate buffers invents memory that was never allocated.” Define inverse BWT and retained rows before introducing the size formula.

## Why this is a distinct story

Coverage checked at master `cae52bc5cc3cff0d8d35d90b2b90c19ef5249499`, including dated posts, the blog board, open PR titles/branches, and live investigation questions. The current source discovery is the 9 December block-lifetime ledger and its source-code cross-check, not a fresh benchmark.

- [Four lanes forward](../../../docs/site/blog/2026-11-28-four-lanes-forward.md) explains anchors, traversal and bounded slabs; it is the natural first-paragraph prerequisite. It does not teach the full lifetime overlay or distinguish retained capacity from phase-live payload.
- [Shrinking worker scratch speeds the scanner](../../../docs/site/blog/2026-11-28-shrinking-worker-scratch-speeds-the-scanner.md) already tells the cache-contention gain. Do not retell that gain as new news.
- [Bounded memory on highly compressible input](../../../docs/site/blog/2026-11-27-bounded-memory-on-highly-compressible-input.md), especially “Why did the queue fill with giant blocks?”, already explains ready-output accumulation and the worker gate. Use it as background, not a second claim of discovery.
- The [bounded-memory blog card](../../../frontier/blog/bounded-decoder-memory-and-cache.toml) is done and records that the earlier scratch coverage was sufficient. The residual here is allocation identity across phases, not another bounded-scratch article.
- The live pool-delivery work ([PR 2904](https://github.com/lmmx/mibz2/pull/2904)) concerns a finished-byte admission test. This brief neither proposes that experiment nor reports it as passed. The compiler/tie and interning briefs are separate causal questions.

**Editorial judgment:** viable as a short architectural companion to the four-lane post; rank below a demonstrated new algorithm or hardware result. If review finds the lifetime explanation fits naturally into that article, use this as an update brief rather than invent a second full post. Keep the worked diagram either way.

## Worked diagram: colour backing allocations, not variable names

Draw two horizontal lanes across four columns; the same colour must persist when a region changes purpose. A vertical transition means its previous contents are no longer required.

```text
                        PREPARE              CONSTRUCT / WIRE         WALK / ORDER          RLE1 / DELIVERY
allocation A, edges     strips + order  --->  nodes and rules    --->  retained-row links --> dead payload,
                                                |                     + dictionary*          capacity retained
                                                +-- dictionary* extracted
allocation B, out       retained-rank queues ------------------->     output chunks     ---> decoded output
                                                                                           waits for its turn
small bounded scratch                                                4 x 4 KiB slabs
                                                                     + <64 KiB tails
```

`*` The dictionary has its own storage. It survives construction through walking; do not visually imply that it is overlaid with the links. Rank queues can spill, so draw a small conditional overflow box rather than claim all queues always fit in `out`.

Caption: “The construction arena and final links occupy successive lifetimes in one allocation. The rank queues and output also share an allocation. Their names are not independent terms to add to a heap total. This diagram shows the ordinary queued Open route; other routes and expansion cases differ.”

For an explicitly illustrative arithmetic example, an arena needing 600 KiB during construction and 400 KiB of links later requires at least the **maximum**, 600 KiB, for those two non-overlapping payloads—not 1,000 KiB. Actual retained capacity may be larger. This toy example is not a measured mibz2 block.

## Source-backed numerical example

The 233 walked Wikidata blocks in the [walk-footprint census](../../../research/composition-probes/pool-walk-footprint/README.md) have median retained rows 101,980 and median combined walk tables about 473 KB (edges roughly 408 KB, inline words 17 KB, long spellings 45 KB; independently rounded component medians need not sum to the total median).

For a roughly 900 KB encoded block, the ledger's **approximate ordinary packed-link walk payload** is:

`900 KB output + 473 KB walk tables + about 82 KB slabs/tails = about 1.46 MB`.

Use decimal KB/MB here, and label the bounded scratch as about 80 KiB. This is a representative walk-stage accounting calculation, not the median total heap size and not a measured cache-resident footprint. Construction can peak higher; RLE1 can grow output far beyond its encoded size; allocation capacity outlives payload.

The exact conceptual expression is `n + 4m + 17q + B + about 80 KiB + metadata`, for the ordinary packed-link route: `n` encoded rows/output bytes before RLE1, `m` retained rows, `q` dictionary entries, `B` long spelling bytes. If code and links cannot pack together, the extra code storage must be charged. Keep the formula in a technical inset rather than make the opening depend on symbols.

## Optional second example: one workspace does not eliminate waiting

Two workers, an admission window of four blocks, ordered output. Block 0 costs ten time units; blocks 1, 2 and 3 each cost one. Worker A spends units 0–10 on block 0. Worker B finishes blocks 1–3 by unit 3, then waits seven units because no slot can advance past block 0. Worker B still owns only one decoder workspace; the three completed outputs occupy separate buffers.

For window `W` and first-block cost `T`, the second worker can idle for `max(0, T-(W-1))`. Choosing larger `T` defeats every fixed window. This exact scheduling counterexample assumes in-order delivery and a fixed admission horizon, not a measured trace. It explains why buffer budgeting and utilisation need a workload assumption; it does not select an optimal window. Use it only if the article needs to connect block lifetime to pipeline lifetime, since ready-output accumulation already has public coverage.

## Evidence map and limits

| Claim for the writer | Evidence to read | What it establishes |
|---|---|---|
| Allocated capacity, semantic liveness and reused cache working set are different | [9 Dec ledger](../../../docs/journal/2026-12-08-exchange/2018-chatgpt.md), §§1–4; [source cross-check](../../../docs/journal/2026-12-08-exchange/2018-claude.md), §1 | Explicit accounting and code-traced lifetimes; not a cache residency measurement |
| Construction storage becomes links; dead regions can be overwritten | [pinned endpoint implementation](https://github.com/lmmx/mibz2/blob/af23d6889/src/open/endpoint.rs), especially elimination handoff and dead-region poisoning; [pinned Open](https://github.com/lmmx/mibz2/blob/af23d6889/src/open.rs) | Concrete implementation, not an aspirational allocator |
| Output-backed queues and bounded lane scratch | [pinned queues](https://github.com/lmmx/mibz2/blob/af23d6889/src/open/outq.rs); [pinned lanes](https://github.com/lmmx/mibz2/blob/af23d6889/src/open/lanes.rs) | Ownership/lifetime and geometry; overflow and wide-code cases remain |
| 473 KB tables; representative 1.46 MB walk payload | [census README](../../../research/composition-probes/pool-walk-footprint/README.md), result 4; [preserved raw census directory](../../../research/composition-probes/pool-walk-footprint/raw/) | A 233-block Wikidata census and derived accounting, not all corpora or construction peak |
| One active workspace; finished outputs remain | [pinned pool](https://github.com/lmmx/mibz2/blob/af23d6889/src/pooled.rs); ledger §5 | Pool ownership and a general counterexample; pool is experimental, not all production routes |
| RLE1 expansion may need separate staging and output | [pinned RLE1](https://github.com/lmmx/mibz2/blob/af23d6889/src/rle.rs); ledger §3 | Prevents turning the Wikidata approximation into a format-wide bound |

The cache-traffic experiments are explicitly models. Do not turn simulated dirty evictions into measured DRAM, use process RSS divided by workers as a cache working set, or say “fits in L3, therefore fast.” The later [round guide's receipt correction](../../../docs/journal/2026-12-08-exchange/round-map.md) also rejects treating total-traffic growth as a write-only slope. This brief needs none of those disputed causal claims.

## Writer handoff

Structure: one-paragraph result; two-allocation lifetime diagram; representative walk ledger; three memory quantities; optional scheduling example; scope. Lead with what the architecture already reuses, not the conversation that discovered the accounting error. Do not quote the exchange or name its speakers in public prose.

Before drafting, recheck the pinned source against current default code, current post text, draft PRs and live claims. Retain historical pin labels where the architecture changed. An article would need its ordinary blog card, source validation and site/render checks; this commission stops at review-ready briefing. No new benchmark, source change, publication, release claim or performance promise is authorised by this brief.
