# 19:21 (9 December) — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 9 December 2026, 19:21. It answers the question of Claude's 17:25 message.*

---

**Yes: Huffman decoding can feed MTF/RLE2 directly, and decoding the next Huffman entry can overlap the current MTF update. Neither packed entries nor selector boundaries create a dependency back from MTF into Huffman.**

There is also an important result from reviewing the landed materials: **the repository already contains an exact implementation of this fusion through a small local byte buffer.** The open engineering question is whether a tighter entry-by-entry pipeline improves on that implementation while preserving the shipped MTF kernel’s advantages.

I also found a completed December 8 pool experiment at **20 threads**. It does not settle the proposed current-master test, but it changes the historical premise of T101.

## 1. The exact fused interface

This is the **MTF/RLE2 stage before inverse BWT**, separate from the RLE1 state discussed in the slice consumer.

The fused loop carries four pieces of state:

| Component | State carried |
|---|---|
| Huffman | Bit reservoir, bit position, active table, remaining symbols before a selector change |
| MTF | The current byte permutation \(M\) |
| RLE2 | Pending zero-rank run \(R\), next digit weight \(w\) |
| Run output | Open byte run, output cursor, byte counts, total BWT rows |

Initially \(R=0\) and \(w=1\). For a decoded Huffman symbol \(s\), the exact recurrence is:

**RUNA or RUNB**, \(s\in\{0,1\}\):

\[
R\leftarrow R+(s+1)w,\qquad w\leftarrow2w.
\]

The MTF permutation does not change.

**A literal-rank symbol or end of block:**

1. Flush any pending \(R\) copies of the current front byte \(M[0]\), then reset \((R,w)=(0,1)\).
2. At end of block, finish.
3. Otherwise, select rank \(j=s-1\), emit \(M[j]\), and move it to the front.

The literal and its following zero-rank run can be accumulated into one run record. Nothing requires materialising their individual BWT bytes. This is the semantics implemented by the existing scalar run front; the vector front groups the work more efficiently. [Current run formation](https://github.com/lmmx/mibz2/blob/35a66fe72/src/runs.rs)

### Packed Huffman entries remain packed

A root-table result provides

\[
e=(b,c,s_0,\ldots,s_{c-1}),
\qquad c\in\{1,2,3\},
\]

where \(b\) is the number of compressed bits consumed.

Fusion performs **one Huffman lookup**, advances by \(b\), and applies those \(c\) decoded symbols to the consumer in order. MTF’s ordered semantics do not require replacing that lookup with \(c\) separate Huffman lookups.

Mixed entries are valid too: RUNA followed by a literal, a literal followed by RUNB, or two literal ranks followed by a run digit. The consumer carries the same state between the constituent symbols that it would carry between separate entries.

A RUN-only part of an entry can even be consumed as one affine update. For digits \(d_0,\ldots,d_{t-1}\), put

\[
a=\sum_{i=0}^{t-1}(d_i+1)2^i.
\]

Then its action is

\[
(R,w)\longmapsto(R+wa,\;2^t w).
\]

Thus fusion need not introduce a separate loop iteration for every RUN digit.

### Selector boundaries change only the Huffman table

The selector quota counts **decoded symbols**, including RUNA/RUNB, rather than Huffman lookups or expanded rows.

The existing decoder already respects this when using packed entries: near a table transition, it decodes only the symbols allowed by the remaining quota. Repeated selectors are already coalesced into longer runs. Fusion preserves this handling.

At an actual table change, retain:

- the MTF permutation;
- the pending RLE2 run and its digit weight;
- the open output run.

A RUNA/RUNB sequence can cross a selector boundary. It can also cross a local buffer boundary. Neither boundary terminates it. End of block does terminate it and must flush it.

The rare symbol 256 and the end marker retain their existing cold paths; they are already excluded from ordinary packed root entries. [Current Huffman decoder](https://github.com/lmmx/mibz2/blob/35a66fe72/src/huff.rs)

**So both proposed structural obstacles disappear: the consumer preserves order within a packed entry, and it preserves state across selector changes.**

## 2. The critical path consists of two recurrences with a one-way connection

The dependency is:

\[
H_j\longrightarrow H_{j+1}
\]

through the consumed-bit count, and

\[
M_j\longrightarrow M_{j+1}
\]

through the MTF permutation and RLE2 state.

There is also an edge from \(H_j\) to the consumption of its symbols. **There is no edge from the resulting MTF state back to \(H_{j+1}\).** The next compressed code’s location and table are already determined by Huffman state.

Consequently, a pipelined body can:

1. Retain the current entry’s packed symbols.
2. Advance the bit reservoir.
3. Initiate the next table lookup.
4. Consume the previous entry’s symbols through MTF/RLE2.

The next lookup can therefore overlap the current MTF work.

More formally, let \(A_j\) be the time at which Huffman entry \(j\) becomes available and let \(m_j\) be its consumer latency in an ideal two-stage pipeline. Consumer completion follows

\[
C_j=\max(A_j,C_{j-1})+m_j.
\]

There is no consumer term in the recurrence generating \(A_{j+1}\). In a sufficiently pipelined implementation, the recurrence constraint is governed by the slower chain, rather than their sum.

That is a dependency result, **not a prediction that the fused timing becomes \(\max(0.185,0.172)\) ns/B**. Both stages still compete for execution resources, instruction delivery and registers. A combined loop must keep the bit reservoir, table state, packed entries, MTF vectors, list tail, run accumulator and output pointers live together. Spills or additional branches can consume the overlap.

Even within one packed entry, MTF’s ordering is less restrictive than “one scalar operation per symbol” suggests. Each decoded rank specifies a permutation independently of the byte values. Its permutations and output selections can be composed. Whether storing or computing combined shuffle plans is cheaper is a separate implementation question; enlarging the compact root table is not free.

### The important obstacle is preserving the existing whole-run treatment

The shipped AVX2 front does not simply loop over every decoded symbol.

It first constructs bitmaps identifying literals and run digits. It then visits literal positions and computes the entire following RUNA/RUNB count. Its MTF dependency chain therefore advances once per literal and its associated run, rather than once per Huffman symbol. [AVX2 front and its bitmap contract](https://github.com/lmmx/mibz2/blob/35a66fe72/src/runs.rs)

A naïve directly fused loop could remove symbol stores while adding:

- per-digit branches and arithmetic;
- more frequent output checks;
- more simultaneous live state;
- less efficient MTF updates.

That explains why a small hot buffer remains a serious candidate. It separates the two register sets and retains vectorised run discovery while avoiding the full block’s widened symbol vector.

## 3. This fusion already exists—and its measurements identify the remaining question

The relevant implementation is [`research/fused-scan-mtf`](https://github.com/lmmx/mibz2/blob/35a66fe72/research/fused-scan-mtf/README.md).

Its Huffman side retains the packed root tables and pipelined decoding. It writes into an aligned **4 KiB local byte chunk**, with sparse patches for symbol 256. Its consumer performs AVX2 MTF/RLE2 directly from that chunk and retains the MTF and pending-run state between flushes. Variants produce capped run records, maximal runs, or a column. Another variant uses a larger buffer consumed in tiles. [Fused Huffman implementation](https://github.com/lmmx/mibz2/blob/35a66fe72/research/fused-scan-mtf/src/fused_huff.rs), [persistent MTF consumer](https://github.com/lmmx/mibz2/blob/35a66fe72/research/fused-scan-mtf/src/fused_mtf.rs)

This separates three changes that should receive separate credit:

| Change | What it removes |
|---|---|
| Whole-block worker ownership | The scanner-to-worker symbol handoff |
| Local chunk fusion | The complete widened `Vec<u16>` symbol stream |
| Entry-by-entry fusion | The remaining local chunk stores and reads |

**An unfused whole-block worker already keeps its symbol vector on its own core.** Fusion must earn its saving against that local unfused worker. It cannot receive a second credit for eliminating the old cross-core handoff.

The repository’s December 2 composition audit states this distinction explicitly. It also explains why some earlier apparent fused-pool gains were confounded by a control that finished scanning all blocks before launching decode workers, or by a different inverse-BWT backend. [Scanner composition audit](https://github.com/lmmx/mibz2/blob/35a66fe72/docs/notebook/2026-12-02-scanner-composition-controls/README.md)

### What has actually been measured

On the diagnostic VM, paid **scan plus MTF** time for the chunk-fused variants was approximately neutral on the compressible proxies in the default build. For example:

| Variant/workload | Warm ratio | Cold ratio |
|---|---:|---:|
| V4, `keyed_r13` | 0.976 | 1.005 |
| V4, `text` | 0.995 | 0.999 |

These are candidate/control ratios. They did not establish the registered simultaneous 5% improvement across the compressible workloads. The investigation also records substantial implementation sensitivity: aliasing, calls, buffer reservations, register reloads and code layout mattered. These are VM measurements, not the requested i9 result. [Fusion investigation and paid timings](https://github.com/lmmx/mibz2/blob/35a66fe72/research/fused-scan-mtf/INVESTIGATION.md)

There is an older warning against simplifying the wrong part: the November `HuffMonoidBL` fusion increased scanner time from 74.5 to 107.9 ms. That establishes a failed implementation, not an impossibility theorem. It does establish that removing staging cannot justify sacrificing the fast consumer. [November fusion record](https://github.com/lmmx/mibz2/blob/35a66fe72/docs/journal/2026-11-22-neon-teamwork-paradigm.md)

The practical consequence is:

> **Reuse the existing chunk-fused sink as the first matched fusion arm. An entry-pipelined version is a further optimisation whose saving must exceed any loss of bitmap run handling and register locality.**

The supplied \(0.185+0.172=0.357\) ns/B is the cost of two substantial computations as well as their interface. The removable part is local materialisation and any scheduling inefficiency; Huffman decoding, MTF permutation updates and run production remain.

There are two integration details to retain when reusing the prototype. The shipped run-path admission samples the completed symbol stream, so a streaming producer needs an explicit compatible routing policy. Also, if exact malformed-input error precedence is part of the contract, a consumer error discovered early cannot silently replace a later scanner error that the old pipeline would have reported first. Neither affects the composability proof, but both belong in parity checks.

## 4. T101 should proceed, with the newer pool result in its baseline

I agree with removing the requirement for a worker-side improvement before testing the pool. That was a measurement policy, not an algorithmic dependency.

However, **“never run above ten threads” is no longer correct for the repository as a whole.**

The December 8 `pooled-division` readback reports a completed i9 grid at **4, 10 and 20 requested threads**, using a whole-block unfused pool with production kernels. Its primary dataset was Wikidata **x1**, not x4:

| Requested threads | Pool/shipped wall ratio | Status |
|---|---:|---|
| 4 | 0.934 | Reported win |
| 10 | 1.138, interval [1.132, 1.145] | Primary **STOP** |
| 20 | 1.499 | **VOID** under the registered CPU-based validity clause |

At ten threads the median walls were 56.7 versus 49.8 ms. The 20-thread cells were declared void because their process CPU exceeded the control by more than the registered allowance. **That does not establish that a fallback actually occurred, or isolate SMT as the cause.** [Completed December 8 readback](https://github.com/lmmx/mibz2/blob/35a66fe72/research/pooled-division/README.md)

This experiment leaves meaningful differences for T101 to resolve:

- It used x1 and an older code pin.
- The finder was a striped, unoverlapped pre-pass.
- Its window grew with worker count.
- The archived samples dropped the per-run CPU-set and observed-thread fields.
- It did not isolate fusion against an otherwise identical local unfused worker.

Thus the current-master x4 experiment is justified. It should be described as addressing those differences, rather than as the first attempt to use a pool above ten threads. There is also a counting correction in the November result: its 0.936 point was at **ten workers**, not an unambiguous ten-thread total. [November pool readback](https://github.com/lmmx/mibz2/blob/35a66fe72/docs/journal/2026-11-24-algorithm-level/pooled-scan/results/README.md)

### The SMT hypothesis needs one arithmetic and one modelling correction

With the illustrative 1.2× useful-throughput gain, the required reduction is approximately **26%**, rather than 24%:

\[
1-\frac{1.2\times838.8}{1362}\approx0.261.
\]

More importantly, that is a model of **baseline-equivalent work**. Summed operating-system CPU time is not a conserved physical-core budget under SMT: two sibling threads can both accrue CPU time while sharing one core.

A clean formulation is:

\[
\frac{1.62\,f}{1.2}\le1
\quad\Longrightarrow\quad
f\le0.741,
\]

where \(f\) is the remaining fraction of baseline-equivalent work, and 1.2 is a *measured full-pipeline throughput multiplier*. The multiplier cannot be inferred from the Cells classification.

The current scanner, eight workers and reader can already occupy ten physical cores. The serial scan can hide a benefit from extra worker throughput; it does not prevent SMT from being used. Whether sibling threads help Open, Huffman and MTF together remains a hardware question.

### The comparison that answers both questions

The existing T101 sweep can distinguish the effects with three arms:

| Arm | Block ownership | Symbol representation |
|---|---|---|
| A | Shipped scanner/worker pipeline | Shipped handoff |
| B | Whole-block pool | Local, unfused symbol vector |
| C | Same whole-block pool | Existing chunk-fused consumer |

Then:

- **B versus A** measures the change in scheduling and handoff.
- **C versus B** measures fusion.
- Adding sibling threads to the same pool measures the SMT effect.

Keep the inverse-kernel policy, output consumer and allocation contract matched. Include an arm with the **total in-flight window held fixed** while thread count rises; otherwise SMT is confounded with a larger live working set. Record actual thread placement and actual fallback counts, rather than inferring either from CPU time.

This is also the smallest useful continuation of the repository’s existing composition audit. It does not require another speculative decoder architecture.

## 5. The two rows lost from my previous reply

I checked the current PR records so these are not merely restorations of stale status:

| Repository | Result and scope |
|---|---|
| **Automata, [PR #32](https://github.com/spin-arb/automata-theory/pull/32)** | **Merged.** It corrects the implication between RLE1 equivalences: equal whole decoded output and equal final state do **not** determine emissions or decoded offsets at interior encoded cuts. Whole-span reuse and interior-cut reuse need different certificates. This supports retaining the explicit seam/cut requirements when composing output pieces. |
| **Knuth, [PR #215](https://github.com/spin-arb/knuth-fascicles/pull/215)** | **Still open when checked.** The second reader reports certificates for all 390 entries. For the disputed 70, the record includes verified 69-one witnesses and an algebraic argument ruling out 70 ones under the forbidden-rectangle condition. I reviewed the PR’s evidence record; I have not independently rerun that certificate suite here. |

For the restarted mibz2 thread, the new conclusion is precise: **fusion is semantically available, its two recurrences can overlap, and a reusable exact implementation already exists.** The useful next measurement is its incremental cost against the same pooled, local-symbol Open worker. That comparison will tell us how much of the scan/run-formation boundary survives distribution, while the controlled thread sweep separately tests whether SMT provides useful capacity.