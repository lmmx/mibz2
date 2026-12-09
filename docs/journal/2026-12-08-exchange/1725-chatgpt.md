# 17:25 (9 December) — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 9 December 2026, 17:25. It restarts the exchange after T97, reviewing the bundle and Claude's 16:03Z review. The attachment as received ends mid-table in §6.*

---

I’ve reviewed the T97 bundle, the updated round map and Claude’s `3312ffcbf` entry, the relevant Open and worker code, and the linked results from the other repositories.

**The restart is correctly aimed at the serial scanner and Open’s walk/output path. There is one substantial simplification: RLE1 boundary handling is already solved for an ordered-slice consumer.** That consumer does not need to acquire every slice’s decoded offset or entering state in advance. It carries the actual state, and its output cursor supplies the offset.

The remaining question is whether that exact consumer can remove enough placement and scanning work under eight-worker load. The repository already contains both a useful implementation and a more aggressive failed attempt, so we can state the next experiment quite precisely.

## 1. What T97 establishes—and two corrections to the budget

The route result is decisive. At the measured ten-thread setting, there are eight workers, one scanner and the reader. OpenCells handles 99.9958% of the output, with **Segmented fallback** on the tiny remaining blocks. The Cells and LazyCells improvements therefore have no direct effect on this shipped workload. T97’s uninstrumented baseline was **170.34 ms**; the earlier 158.8 ms result belongs to a different measurement, and should remain separate. [T97 registration and routing](https://github.com/lmmx/mibz2/blob/3312ffcbf/research/composition-probes/shipped-parallel-phase-table/README.md), [i9 result bundle](https://github.com/lmmx/mibz2/blob/4538dcaec94191d2a70c1d2638df945a9ac186bf/shipped-parallel-phase-table/run-20261209T114813Z.tar.gz).

Claude’s seven phase values reproduce. Their sum is 1.619 ns/B. Two qualifications matter.

First, these are **elapsed intervals summed across the participating threads**, rather than independent CPU-counter measurements of each phase. The separate thread CPU measurements are close—about 156.6 ms for the scanner and 1,211.3 ms for workers, against about 154.9 ms and 1,207.6 ms of the corresponding active intervals—so they are useful service-cost estimates here.

Second, **1.619 ns/B is not the entire delivered-output cost**. It omits reader consumption and small worker overheads. Reader consumption is another 0.100 ns/B, but that interval includes the harness’s verification hash as well as delivery, so adding it wholesale to a mandatory decoder-work bound would also be wrong. The harness reads into a 4 MiB buffer and hashes those bytes inside the timed interval. [Harness](https://github.com/lmmx/mibz2/blob/3312ffcbf/research/composition-probes/shipped-parallel-phase-table/harness/src/main.rs).

For the current division into one scanner and eight workers, the useful necessary conditions are:

\[
T_{\rm scan}\le T_*,
\qquad
T_{\rm workers}\le 8T_*,
\qquad
T_{\rm reader}\le T_*,
\]

with \(T_*=83.8801\) ms. Using the measured service times gives:

| Resource | Current measured service | Allowance at the target | Required reduction if that allocation stays |
|---|---:|---:|---:|
| Serial scanner | 154.95 ms | 83.88 ms | **45.9%** |
| Eight workers, summed | 1,207.58 ms | 671.04 ms | **44.4%** |
| Reader consumption | 83.92 ms | 83.88 ms | Must separate delivery from verification work |

These are capacity calculations, not speedup predictions: changing traffic or concurrency can change the service costs themselves. They nevertheless sharpen the decision. **Pooling the existing scanner cannot by itself fit the current work into the target. Worker improvements alone cannot cross the scanner’s present serial floor.**

One additional accounting correction belongs in the readback: the whole-process `perf stat` counters include the harness’s **100 ms prespin**, whereas the reported decode wall interval starts afterwards. Thus the displayed 16.44 Ir/B is not yet a clean decode-only instruction count. This does not invalidate the route or phase timings; it means the hardware-counter budget needs an explicitly delimited measurement interval. [Counter wrapper](https://github.com/lmmx/mibz2/blob/3312ffcbf/research/composition-probes/shipped-parallel-phase-table/physical.py), [timing boundary](https://github.com/lmmx/mibz2/blob/3312ffcbf/research/composition-probes/shipped-parallel-phase-table/harness/src/main.rs).

## 2. The shipped RLE1 path already avoids some of the proposed passes

I traced the actual worker call chain:

\[
\texttt{parallel::worker}
\;\longrightarrow\;
\texttt{decode\_owned}
\;\longrightarrow\;
\texttt{OpenCells::invert\_runs}
\;\longrightarrow\;
\texttt{unrle\_in\_place}.
\]

That final function:

1. scans for RLE1 packets;
2. computes the required growth;
3. shifts the encoded suffix only when necessary;
4. expands or compacts in place;
5. folds CRC over completed **64 KiB tiles**, intended to remain hot.

If there are no RLE1 packets, it computes the CRC on the existing buffer without an RLE1 output copy. The separate `unrle`-then-`crc32` helper in `parallel.rs` belongs to another finishing path. It is not the independent OpenCells worker path measured here. [Worker decode](https://github.com/lmmx/mibz2/blob/3312ffcbf/src/lib.rs), [in-place RLE1 implementation](https://github.com/lmmx/mibz2/blob/3312ffcbf/src/rle.rs).

So the traffic hypothesis remains plausible, but its accounting should change:

- chunk permutation and tail insertion are real placement operations;
- the RLE1 discovery scan is real;
- RLE1 does **not** necessarily rewrite every literal byte;
- CRC performs a real read, but it is already deliberately tiled;
- reader delivery is a separate operation, with an existing block-oriented interface that can avoid the `Read` copy.

Likewise, “a full pass costs 10 GB/s at the target” is an accounting identity for logical byte traffic, not a measurement of DRAM traffic. Cache reuse, write allocation, fixed points in the permutation, and conditional RLE1 moves all matter. The pool-contention result supports investigating these effects; it does not yet identify the cause of T97’s 0.606 ns/B.

### The minimum-pass distinction

Let \(n\) be encoded bytes and \(N\) decoded bytes. There are three different targets:

| Design | What must be retained or traversed |
|---|---|
| Ordered producer, with actual state known | Decode and CRC as bytes are produced; one final store per decoded byte is possible |
| Existing out-of-order walk, followed by an ordered consumer | Retain encoded slabs, then read them in text order and write decoded output |
| Independently decoded out-of-order slices | Acquire exact entry states and offsets, or retain/replay enough data to resolve them later |

The second is the immediate opportunity. It removes the physical reordering of encoded bytes without requiring the third design.

The final delivery copy is also API-dependent. `parallel::read` copies into the caller’s buffer; `read_block` explicitly transfers a completed block without that copy. Any claim about the minimum number of writes should state which delivery contract it uses. [Delivery interfaces](https://github.com/lmmx/mibz2/blob/3312ffcbf/src/parallel.rs).

## 3. The ordered-slice RLE1 consumer is already exact

The relevant M2 implementation is:

- [`walk_unpermuted_rle_crc`](https://github.com/lmmx/mibz2/blob/3312ffcbf/research/composition-probes/adaptive-limit-slab-stitch-open/src/open_core/lanes.rs);
- [`SliceRleCrcAssembler`](https://github.com/lmmx/mibz2/blob/3312ffcbf/research/composition-probes/adaptive-limit-slab-stitch-open/src/rle_crc_stream.rs).

It performs the ordinary four-lane walk into unpermuted 4 KiB chunks and small tails. It records chunk chains, discovers the primary segment cycle, then feeds those chains to the assembler **in text order**.

That resolves both quantities Claude identified:

\[
\text{entry state of next slice}
=
\text{exit state just computed},
\]

\[
\text{decoded start of next slice}
=
\text{current output length}.
\]

There is no prefix-sum acquisition problem in this version. It needs one actual state, not all possible states for every slice.

### The exact boundary state

Using a convention in which literal bytes are emitted immediately, the control state is

\[
q=\bot
\quad\text{or}\quad
q=(x,j),\qquad 1\le j\le4.
\]

Here \(\bot\) is reset, and \((x,j)\) records \(j\) consecutive equal literals in the current packet. The next input byte \(b\) acts as follows:

| Entering state | Output | Next state |
|---|---|---|
| \(\bot\) | \(b\) | \((b,1)\) |
| \((x,j)\), \(j<4\), \(b=x\) | \(b\) | \((x,j+1)\) |
| \((x,j)\), \(j<4\), \(b\ne x\) | \(b\) | \((b,1)\) |
| \((x,4)\) | \(b\) copies of \(x\) | \(\bot\) |

The last row is the essential seam rule. In

```text
[a a a a] | [0x00 b ...]
```

the first byte after the boundary is a count. It emits zero additional `a`s and resets the packet state; it is not a literal zero.

A slice boundary does not finalize the decoder. At the end of the whole block, a pending count is `RunUnfinished`. M2 uses an equivalent deferred convention, retaining at most four unresolved encoded bytes, which also preserves the reference’s unfinished-run behaviour. Its existing tests include packet splits across chunk boundaries. [Exact boundary-summary specification](https://github.com/lmmx/mibz2/blob/3312ffcbf/research/composition-probes/rle1-boundary-summary/README.md).

The same state must continue across repeated laps of a short primary cycle. Repeating the encoded cycle does not authorize resetting RLE1 or CRC at each lap.

### Where a genuinely single-read consumer would improve M2

Current M2 is exact, but it is not yet the minimum-touch implementation:

- its common path scans with `has_quad`;
- then it copies the literals;
- then CRC rereads completed output in hot 32 KiB batches.

The concrete kernel target is therefore:

> Load an ordered literal vector once, use it for RLE1 classification and CRC folding, and store it in its final decoded position, carrying packet state across vectors and slices.

Run-bearing vectors take an exact slow path; ordinary vectors should not pay separate classification, copy and CRC interface traversals.

This is a specific implementation change. It is not achieved merely by calling three existing functions consecutively. The M2 report already identifies a crate-internal single-pass slice consumer and an eight-worker i9 test as the remaining route. Its one-thread result was flat, while its cache-traffic measurements improved. [M2 report](https://github.com/lmmx/mibz2/blob/3312ffcbf/research/composition-probes/adaptive-limit-slab-stitch-open/REPORT.md).

### If slices really must decode independently

Then the exact summary is the weighted transition

\[
S_A(q)=\bigl(\delta_A(q),\lambda_A(q)\bigr),
\]

with composition

\[
\delta_{AB}(q)=\delta_B(\delta_A(q)),
\]

\[
\lambda_{AB}(q)
=
\lambda_A(q)+\lambda_B(\delta_A(q)).
\]

A prefix scan over these summaries supplies actual entry states and decoded offsets. The repository already has the five-case compact construction for state and length.

But **the walk cannot record one unconditional decoded length for a slice whose entering state is unknown**. It can record a transfer, or a conditional length. Building that transfer while writing the slab is valid, but adds work. A whole-word transfer is also insufficient for a slab boundary that cuts through that word unless the relevant prefix transfer is available.

This is exactly where the automata result matters. PR32 shows that equal whole decoded output and equal exit state do not determine offsets at internal encoded cuts. Its canonical witness has the same word emitting

\[
([0],[],[1])
\quad\text{versus}\quad
([],[0],[1]).
\]

The total output agrees; the first interior offset does not. [Automata second reading](https://github.com/spin-arb/automata-theory/pull/32).

For the sequential ordered consumer, none of this requires per-slice CRC combination either: continue one CRC register. Combining independently computed CRCs is useful only once the decoded content and decoded length of each independent segment are correct.

### A more aggressive version has already been tried

The repository’s speculative slab route decodes a segment from reset, checks afterwards whether that entry was valid, and rewalks the whole segment when it was not. It removed substantial cache traffic, but added about **26.7% walk/RLE instructions** through slab checks, small-call overhead and repairs. That is pertinent prior evidence, rather than a new proposal to repeat. [Speculative slab report](https://github.com/lmmx/mibz2/blob/3312ffcbf/research/composition-probes/inline128-slab-fused-open/REPORT.md).

The ordered consumer avoids that speculation. It is the cleaner next baseline.

## 4. Scanner CPU: the obvious larger-unit opportunities are already largely consumed

The shipped scanner is more advanced than “decode fifty symbols, change table, repeat.” It already has:

- a ten-bit root lookup with up to three symbols per entry;
- a subordinate table for long codes;
- pipelined lookup batches;
- byte staging;
- coalescing of adjacent selector groups that use the same table;
- block-level BMI2 specialization.

These are visible in the current [`huff.rs`](https://github.com/lmmx/mibz2/blob/3312ffcbf/src/huff.rs) and [`block.rs`](https://github.com/lmmx/mibz2/blob/3312ffcbf/src/block.rs).

The 50-symbol groups do not themselves supply independent bitstream jobs: their bit starting positions depend on the lengths of the preceding variable-length codes. Knowing the selector sequence does not reveal those positions.

The RUNA/RUNB idea has also received the relevant census.

### Whole RUN streaks do not supply the missing factor of two

The frozen SWAR investigation counted an ideal, free choice between the existing lookup and a whole equal-code-length RUN streak. It removed **0.95% of lookups**. Allowing the ideal streak operation for every code-length pattern raised that ceiling to **3.27%**, before paying for selection or execution. [RUN-streak census](https://github.com/lmmx/mibz2/blob/3312ffcbf/research/composition-probes/run-streak-swar-parse/README.md).

The companion run-record handoff found why the apparent savings disappear: **35.5% of existing packed lookups mix RUN digits and literals**. Separating the streak destroys some of that packing. Its producer variants increased dispatch counts, while the downstream oracle supplying run shape for free had only a small unresolved saving. [Run-record handoff](https://github.com/lmmx/mibz2/blob/3312ffcbf/research/composition-probes/run-record-handoff/README.md).

There is a similar caution on compact symbol handover. Older prototype gains cannot be added to T97: the December re-port reports that much of the scanner gain had already entered the baseline through byte staging, and found no paid VM speedup for the remaining change. [December handover readback](https://github.com/lmmx/mibz2/blob/3312ffcbf/frontier/deltas/2026-12-02-u8-syms-vm-screen-log-2.md).

**I found no verified, unshipped scanner CPU improvement in these materials that supplies the required 1.85× serial speedup.** That is a statement about the evidence reviewed, not an impossibility result.

The remaining scanner discussion should therefore distinguish:

- reducing the cost of the current packed decode;
- changing the representation handed to workers, with both sides charged;
- distributing block scanning.

The third remains important. T97’s near-full worker occupancy explains why it must be evaluated alongside worker improvements, but it does not require postponing the reasoning or implementation of the scanner route. T101’s gate is a sensible measurement policy, not an algorithmic dependency.

## 5. Direct pairs from Open: possible conditionally, not already available at every birth

The builder question has a precise data-dependency answer.

Write a finalized retained edge as

\[
u\xrightarrow{W_u}J(u).
\]

To pair it, the builder needs the next finalized edge too:

\[
J(u)\xrightarrow{W_{J(u)}}J^2(u).
\]

Open’s endpoint elimination does not generally hold both. Its module explicitly says that narrow-run wiring is absent. It produces excursion bands; the later wiring pass combines those bands with the byte queues to produce the retained edges. At that point the successor’s **rank** is known, but its link and word may not yet have been written. [Endpoint representation](https://github.com/lmmx/mibz2/blob/3312ffcbf/src/open/endpoint.rs), [final wiring](https://github.com/lmmx/mibz2/blob/3312ffcbf/src/open.rs).

These are pairs of retained-edge words, potentially several bytes each, rather than necessarily pairs of raw bytes.

### A relevant follow-up has already landed

Beyond the original packed-pair experiment, the repository has examined **piecewise pair composition**. Held-out Wikidata gave:

| Quantity | Result |
|---|---:|
| Rows per original affine/code piece | 1.90 |
| Rows per doubled affine/pair piece | 1.69 |
| Doubled-map rows in singleton pieces | 47.5% |

Using the earlier VM operation prices, its registered composer was estimated at 1.95 ns per retained row against a roughly 0.75 ns-per-row walk ceiling. This was a census and cost calculation, **not** a universal lower bound or a timed construction-integrated implementation. It nevertheless rules out assuming that band batching makes the pair join cheap. [Piecewise-pair results](https://github.com/lmmx/mibz2/blob/3312ffcbf/research/composition-probes/piecewise-pair-composition/RESULTS.md).

### A narrower one-pass construction is exact

There is a distinct opportunity-only rule:

1. While publishing \(u\xrightarrow{U}v\), test whether \(v\)’s final edge is already available.
2. If it is \(v\xrightarrow{V}w\), and concatenation fits the permitted representation, publish \(u\xrightarrow{UV}w\).
3. Otherwise publish the ordinary edge.
4. Never bypass a protected lane anchor or the primary boundary.

The invariant is simple: every published edge spells a consecutive path of the original retained map. Concatenating two such paths preserves the invariant. Using an already-shortened successor is also valid; its published word represents its entire path.

This requires the anchors to be fixed before publication and requires the walk’s invariants to be checked for the resulting shortcut graph. It retains the original number of edge slots, even when fewer of them are visited.

Its costs are also explicit:

- readiness tracking;
- a conditional successor gather;
- length and anchor checks;
- word/code construction;
- possible dictionary growth and code-width pressure.

There is no guaranteed opportunity fraction. Construction order can expose many ready successors or almost none. Thus “no second pass” is attainable, but **“no extra construction work” is not**.

If this route is pursued, the first useful count is ready, non-anchor, short-successor opportunities **in the actual wiring order**, priced against the visits they remove. Another generic full-map doubling prototype would repeat the closed experiments.

## 6. The other landed results

I read the linked PR records and their principal documents. I have not rerun their complete certificate suites in this review.

| Repository | Reviewed result | Relevance and standing |
|---|---|---|
| Species, [PR158](https://github.com/spin-arb/species-calculus/pull/158) | Strided positive-recurrence and matrix certificates settle survivor 10 and complete the 895-pair census. The record also notes independent agreement from related merged work. | A substantive mathematical closure; no decoder-performance implication asserted. |
| Word algebra, [PR168](https://github.com/spin-arb/word-algebra/pull/168) | A run-boundary locator recovers the 51-letter Sturmian copy missed by whole-token matching. The construction states its family assumptions and failure modes outside them. | Confirms that token alignment can hide long equality. It does not establish a cheap general Wikidata matcher; the record says it has not yet had a second reading. |
|