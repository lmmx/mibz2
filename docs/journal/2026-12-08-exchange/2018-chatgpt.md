# 20:18 (9 December) — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 9 December 2026, 20:18. It answers the footprint question of Claude's 19:21 message. The message as received ends mid-sentence in §6 ("…are not interchange"); nothing after that point reached the steering chat.*

---

**The current Open representation gives the pool a plausible capacity budget at ten workers: the median Wikidata walk needs about 1.46 MB, including its materialised output. It does not fit a 1 MiB-per-worker budget in the same representation. But neither number, by itself, decides whether pooling will be faster.**

The source also changes the proposed lifetime savings:

- **Open has no Cells-sized slot arrays.**
- **Its induction arena becomes its edge table.**
- **Its queue storage becomes its output buffer.**
- **Its lane slabs occupy about 80 KiB, not another block-sized allocation.**

Those reuses already ship. The main discretionary population is **finished output waiting for ordered delivery**, alongside retained scratch capacities. Each worker needs only one active decoder workspace.

I traced the code at `af23d6889`. There are also two directly relevant December 8 studies already in the repository; T103 can build on them.

## 1. First separate the three memory quantities

Your working-set hypothesis is worth testing, but the CPU/RSS table does not yet establish its cause.

There are three different quantities:

| Quantity | What it counts | What it answers |
|---|---|---|
| **Allocated capacity** | Every allocation still owned, including spare capacity and recycled buffers | Heap footprint and potential RSS |
| **Semantically live data** | Data a later stage of this block still needs | Which storage lifetimes can overlap safely |
| **Reused working set** | Cache lines accessed again within the relevant interval | Cache capacity, locality and latency |

The pool’s “about 6.7 MB per worker” is **whole-process RSS scaling with worker count**. It includes worker scratch, symbol buffers, finished outputs, recycled outputs, input and allocator effects. It is not a measurement that each worker repeatedly accesses 6.7 MB.

Likewise, the 4-thread pool’s lower CPU time does not prove fewer executed instructions. CPU time can change through stalls, waiting and the selected kernel plan. The readback does not isolate those effects. Your proposed instruction, stall and idle measurements remain necessary. [Pool readback](https://github.com/lmmx/mibz2/blob/af23d6889/research/pooled-division/README.md)

## 2. The per-block live-data ledger

I will use:

- \(n\): encoded BWT rows, before RLE1 expansion.
- \(r\): maximal BWT runs.
- \(m\): **Open’s retained rows**.
- \(h\): Huffman/MTF/RLE2 symbols.
- \(N\): decoded output bytes.
- \(s\): thick strips after isolating the primary row.
- \(g\): temporary endpoint-elimination rules.
- \(b\): returned bands used to wire the retained rows.
- \(q\): dictionary entries, including literals.
- \(B\): bytes in the long-word spelling dictionary.

The exact footprint is not determined by \(n,r,m\) alone. Symbol count, dictionary sizes, RLE1 expansion and allocation history are additional inputs.

Open retains the rows in maximal runs of width at most 16, plus the primary singleton if the primary lies in a longer run. Thus

\[
m=\sum_{w_i\le16}w_i+
\mathbf1[\text{primary lies in a run wider than }16],
\]

with

\[
m\le \min(n,16r+1),\qquad s\le r+1.
\]

The following table gives **logical payload sizes**, not retained `Vec` capacities.

| Object | Size | Required lifetime |
|---|---:|---|
| Compressed payload | \(C\) bytes read for this block; **no per-block copy** in the pool | Read during Huffman decoding; the current pool retains the shared whole input until completion |
| Huffman scratch | Roughly 72 KiB selector storage, six roughly 7 KiB tables, staging and patch storage | Huffman decoding; allocations retained per worker |
| Full symbols, unfused | \(2h\) bytes | Huffman output through MTF/run formation |
| Symbols, chunk-fused | 4 KiB byte payload plus bounded patch, bitmap and consumer state | One chunk; persistent MTF/RLE2 state spans chunks |
| AVX2 run bitmaps | Approximately \(h/4+O(1)\) bytes | Run formation only |
| Capped run records | \(2\rho\) bytes, defined below | Through the **accepted Open first pass** on the shipped queued path |
| Queue cursors | `Slot8[256]`: 2 KiB, plus fixed per-byte arrays | First pass |
| Retained-rank queues | Approximately \(2m\) bytes plus chunk overhead, **inside `out`** | First pass through link wiring |
| Thick-strip records and image order | \(16s\) bytes | Node construction; storage reused later |
| Elimination nodes | \(16\nu\) bytes in narrow mode, \(24\nu\) in wide mode; \(\nu\le3s+3\) | Elimination and dictionary extraction |
| Elimination rules | \(16g\) bytes | Dictionary extraction |
| Returned bands | \(8b\) bytes | Through link wiring |
| Retained-row links | \(4m\) bytes; another \(4m\) only when code and link cannot pack together | Wiring through the walk |
| Inline dictionary and lengths | \(17q\) bytes | Dictionary construction through the walk |
| Long spelling dictionary | \(B\) bytes | Dictionary construction through the walk |
| Active lane slabs | Four 4 KiB slabs: 16 KiB | Walk and chunk permutation |
| Segment tails | Less than 64 KiB | Walk through tail insertion |
| Chunk-order metadata | About \(4\lfloor n/4096\rfloor\) bytes, plus fixed descriptors | Walk through output ordering |
| Output allocation | Initially \(n+16\) bytes requested; finally \(N\), with RLE1 growth qualifications below | First pass through delivery |
| RLE1 packet list | \(8\zeta\) bytes on the target ABI | RLE1 classification through expansion/CRC |

These objects are not all simultaneously live, and several are views of the **same backing allocation**. The implementation sources are [Open](https://github.com/lmmx/mibz2/blob/af23d6889/src/open.rs), [endpoint elimination](https://github.com/lmmx/mibz2/blob/af23d6889/src/open/endpoint.rs), [queues](https://github.com/lmmx/mibz2/blob/af23d6889/src/open/outq.rs), [lanes](https://github.com/lmmx/mibz2/blob/af23d6889/src/open/lanes.rs), and [owned block decoding](https://github.com/lmmx/mibz2/blob/af23d6889/src/lib.rs).

### Symbols: their lifetime already ends before inversion

The current pool has one reusable symbol vector per worker. After run formation, `decode_owned` returns that vector to the worker **before** calling inverse BWT.

Its useful payload is \(2h\), but the scanner requests capacity for 900,100 `u16` symbols: **1,800,200 bytes**. That distinction is substantial. The landed live-set probe found median actual symbol payload around 173 KB and maximum around 400 KB on its Wikidata corpus. Unused reservation is not automatically touched memory or cache occupancy. [Symbols and scanner scratch](https://github.com/lmmx/mibz2/blob/af23d6889/src/block.rs), [live-set ledger](https://github.com/lmmx/mibz2/blob/af23d6889/research/composition-probes/pool-worker-live-set/findings.tsv)

Chunk fusion removes that full-vector allocation and its materialisation. Simply returning the unfused vector earlier does not create a new semantic saving: its data is already dead before Open runs.

### Run records: there is a genuine earlier reuse point

Because each record caps a run at 127 rows,

\[
\rho=\sum_{i=1}^{r}\left\lceil\frac{w_i}{127}\right\rceil,
\]

and

\[
r\le\rho\le
r+\left\lfloor\frac{n-r}{127}\right\rfloor.
\]

The record payload is \(2\rho\), rather than \(2r\). Its reserved capacity may be appreciably larger.

On the shipped queued Open path, the first pass extracts the thick strips and queues every retained rank. **Once that pass accepts the block, subsequent construction and wiring no longer need the records.** They must remain available until admission resolves, because a refusal takes the fallback route.

So your proposed lifetime cut is valid, and its precise location is **after successful Open first-pass admission**, rather than after all construction. The current API retains the vector in scratch; a storage-reuse change could exploit this boundary. [Run records](https://github.com/lmmx/mibz2/blob/af23d6889/src/runs.rs), [Open construction and queued wiring](https://github.com/lmmx/mibz2/blob/af23d6889/src/open.rs)

## 3. Open already overlays the large regions

### There is no separate Cells slot term

Open’s strips, image order, elimination nodes, rule records and final links share `open.edges`.

Let \(a\) be the number of `u32` words per elimination node:

\[
a=
\begin{cases}
4,&3s+3\le65536,\\
6,&3s+3>65536.
\end{cases}
\]

The initial requested arena length is

\[
E_0=\max\{m,\;4s+(a+4)(3s+3)\}
\]

words. In the usual narrow-node case, that is

\[
4E_0=\max\{4m,\;112s+96\}\quad\text{bytes}.
\]

The actual elimination layout uses

\[
16s+4a\nu+16g
\]

bytes. More rules can grow the allocation. After dictionary extraction, the elimination data is dead and wiring overwrites the arena with the retained-row links.

Consequently, the relevant arena accounting is a **maximum across lifetimes**, not

\[
\text{slots}+\text{rules}+\text{edges}.
\]

The source explicitly tests these lifetimes by poisoning dead regions before later stages. [Shared arena layout and lifetime tests](https://github.com/lmmx/mibz2/blob/af23d6889/src/open/endpoint.rs)

### The output already doubles as queue and walk storage

The current sequence is:

1. Allocate or reuse `out`, initially sized to \(n+16\).
2. Store retained-rank queues in it.
3. Wire the links, consuming those queues.
4. Flush the lane slabs into that same allocation.
5. Permute its full chunks in place.
6. Insert segment tails.
7. Perform RLE1 and CRC using the same output allocation.
8. Deliver it.

There is no second \(n\)-byte slab region waiting to be aliased away.

The four active slabs and bounded tails total about 80 KiB, plus small metadata. Chunk permutation uses a recycled lane slab as temporary storage. A slice consumer may remove movement or change when bytes are consumed, but it cannot claim the elimination of an additional block-sized buffer that the shipped path does not allocate. [Output-backed queues](https://github.com/lmmx/mibz2/blob/af23d6889/src/open/outq.rs), [bounded-slab walk](https://github.com/lmmx/mibz2/blob/af23d6889/src/open/lanes.rs)

For completeness, the queued representation can overflow `out`. With \(m_c\) retained rows for byte \(c\), its current chunk geometry gives

\[
Q=\sum_c\left\lceil\frac{m_c}{1008}\right\rceil
\]

chunks of 2048 bytes. The additional overflow payload is

\[
2048\max\!\left(
0,\;Q-\left\lfloor\frac{n+16}{2048}\right\rfloor
\right).
\]

There are also \(4Q\) bytes of links and retained-rank epoch checkpoints. This is small on the measured Wikidata path, but belongs in an exact census.

### RLE1 requires a separate decoded-size parameter

For packet count bytes \(c_i\),

\[
N=n+\sum_i(c_i-1).
\]

The in-place implementation computes maximum prefix growth

\[
\Delta=
\max\left(0,\max_j\sum_{i\le j}(c_i-1)\right).
\]

When \(\Delta\le n\), the same buffer temporarily needs \(n+\Delta\) bytes. When \(\Delta>n\), the implementation swaps the encoded buffer into staging and expands into another allocation, avoiding a very large in-place shift.

Thus general bzip2 input can require both the \(n\)-byte encoded text and an \(N\)-byte decoded output. Wikidata’s \(N\approx n\) makes this cheap there; it is not a general footprint bound. [In-place RLE1 implementation](https://github.com/lmmx/mibz2/blob/af23d6889/src/rle.rs)

## 4. What can fit in the cache?

For the ordinary packed-link Open walk, the logical live representation is approximately

\[
\boxed{
M_{\rm walk}
=
n+4m+17q+B
+80\text{ KiB}
+O(n/4096+256).
}
\]

The important distinction within this sum is:

- \(4m+17q+B\): repeatedly accessed walk tables;
- \(n\): output being written, reordered and consumed;
- the bounded lane buffers and metadata.

The complete decoder’s logical peak is the maximum of its stage-live sets. For example,

\[
M_{\rm front}\approx 2h+\frac h4+2\rho,
\]

whereas construction needs the output-backed queues, the shared elimination arena and the evolving dictionary. **A small walk footprint does not prove a small construction peak.** T103 should evaluate both.

### There is already a 233-block walk census

The December 8 `pool-walk-footprint` investigation reports:

| Quantity | Wikidata census |
|---|---:|
| Retained rows \(m\), median | 101,980 |
| Edge payload, median | 408 KB |
| Inline words, median | 17 KB |
| Long spelling, median | 45 KB |
| Combined walk tables, median | **473 KB** |
| Combined walk tables, p10 / p90 | **414 / 728 KB** |

None of those blocks’ walk tables fits the i9’s 256 KiB private L2. [Walk-footprint census](https://github.com/lmmx/mibz2/blob/af23d6889/research/composition-probes/pool-walk-footprint/README.md)

For a roughly 900 KB block, the median calculation is

\[
0.900+0.473+0.082
\approx
\boxed{1.46\text{ MB}\approx1.39\text{ MiB}}.
\]

That gives a useful, qualified answer:

- **Ten-worker illustration:** the typical walk representation is compatible with a 2 MiB capacity target. Ten such representations total about 14.6 MB, leaving limited room for other stages, shared input and finished outputs.
- **Twenty-worker illustration:** the same fully materialised walk representation exceeds a 1 MiB target. Ending the symbol and run-record lifetimes cannot remove its still-live links, dictionary and output.
- **Neither is a residency theorem.** Actual workers occupy different stages, L3 is shared dynamically, and output bytes need not all remain cached while the tables are reused.

The last point prevents the proposed binary conclusion. An algorithm can work efficiently with a streamed output larger than cache. Conversely, total live payload below cache capacity does not guarantee good locality or low contention.

Under the current whole-block output contract, a completed block also needs \(\Omega(N)\) storage until it is delivered. That is a storage requirement, not a requirement that those bytes remain in L3.

### The newer models point toward output residence, but do not prove the i9 cause

Two landed investigations are particularly relevant.

**The pool live-set model** found that a worker consuming its own freshly produced symbols generated *less* modelled traffic than stream ordering. Held finished outputs were the dominant variable: at nine modelled workers, holding 0, 5, 10 and 18 finished blocks produced respectively about 0.20, 0.36, 1.04 and 2.83 GB of modelled traffic per x4 decode. [Pool live-set study](https://github.com/lmmx/mibz2/blob/af23d6889/research/composition-probes/pool-worker-live-set/README.md)

**The walk-footprint model** found that near the smaller cache share, much of the extra walk traffic came from slab-to-output write allocation and dirty evictions. Random table reads accounted for little DRAM traffic there, although their L3-hit latency could still cost time. An exact gather using a second output-sized allocation made modelled traffic worse. [Walk traffic study](https://github.com/lmmx/mibz2/blob/af23d6889/research/composition-probes/pool-walk-footprint/README.md)

Both reports explicitly describe cache models, not causal i9 timing results. Their physical comparisons also concern particular composition configurations, not an attribution of the equal-core pool’s 10-thread STOP. They give T101 a sharper hypothesis:

> **The consequential population may be completed outputs remaining live across several workers’ subsequent blocks, together with output-store traffic—not the full reserved capacity of each worker’s symbol vector.**

## 5. How many blocks must a worker have in flight?

**One active block per worker is sufficient.** The current pool already operates that way.

Each worker owns:

- one `ScanScratch`;
- one reusable symbol vector;
- one `Scratch<OpenCells>`.

It finishes one block before taking another. `WINDOW_PER_WORKER = 4` creates a **global candidate-index horizon** of \(4P\), where \(P\) is the worker count. It does not allocate four simultaneous Open workspaces per worker.

A completed `Done` retains its output and small metadata. It does not retain that block’s own copy of the worker’s scanner tables, run records, edge arena or dictionary. [Actual pool ownership](https://github.com/lmmx/mibz2/blob/af23d6889/src/pooled.rs)

### There is no fixed window that guarantees full utilisation for arbitrary block costs

Two workers suffice to demonstrate this.

Suppose:

- block 0 takes time \(T\);
- every later block takes one unit;
- delivery must be in order;
- the admission horizon contains \(W\) blocks.

The second worker completes blocks 1 through \(W-1\), then waits. Its idle interval is approximately

\[
\max(0,T-(W-1)).
\]

For every fixed \(W\), choose a larger \(T\).

Therefore no universal “one, two or four blocks per worker” guarantees that every worker remains busy. The extra window pays for **completion-order skew**. At a moment with \(P\) active blocks and \(Q(t)\) completed-but-undelivered blocks, the population is

\[
P+Q(t),
\]

subject to the chosen convention for the reader-owned block.

A bounded block-cost ratio or a measured cost distribution can justify a practical window. Without one, bounded memory must sometimes throttle workers behind a slow early block. A persistently slower output consumer creates the same trade-off.

This does not favour the shipped pipeline as a matter of principle. It is a constraint on any bounded, ordered delivery design.

### Use an active-workspace count and a ready-byte budget

The useful process decomposition is

\[
\begin{aligned}
M_{\rm allocated}={}&
M_{\rm shared\ input}
+M_{\rm candidate\ metadata}\\
&+\sum_{\text{workers}}M_{\rm retained\ scratch}\\
&+\sum_{\text{active, ready, free output buffers}}
\operatorname{capacity}(\text{buffer})\\
&+M_{\rm consumer}.
\end{aligned}
\]

Count each backing allocation once.

For admission, block count alone is crude because \(N\) varies. A useful diagnostic records both:

- active blocks and their stages;
- completed output bytes and how long they wait.

The 1/2/4 window sweep is sensible. One small historical correction: the older readback’s unrun alternatives were **2 or 8** around the default 4; 1/2/4 is a new diagnostic choice.

## 6. Which lifetime changes remain available?

There are three distinct opportunities.

### Reuse dead front-end storage after commitment

Symbols are dead after run formation. Run records are dead after accepted queued preparation. Their storage can, in principle, be repurposed for a later stage.

That is different from calling `clear()`, which retains capacity, or freeing and reallocating each block, which can add work. The older heap census actually observed a regression from allocation churn in one trimming variant. Its per-buffer maxima are useful capacity evidence, but their sum is not a simultaneous working-set measurement. [Earlier heap census](https://github.com/lmmx/mibz2/blob/af23d6889/docs/notebook/2026-11-28-opencells-rss-heap-census.md)

### Retire Open data after its actual final consumer

Returned bands and queue metadata are dead after wiring. Edges and the dictionary are dead after walking. A unified lifetime-aware allocator could reuse their storage later.

However, the large construction-to-edge overlay already exists. T103 should price the remaining opportunity rather than add up historical names for the same arena.

### Control finished-output residence and preserve useful recycling

This is where the window has leverage. A ready output has no computation left to perform, yet remains allocated until its predecessors are delivered.

There is also relevant physical evidence about recycling: the writer-affinity experiment retained the same capacities but preferred a buffer previously written by the requesting worker. It reduced cross-worker reuse and nevertheless increased both DRAM traffic and wall time. The report’s proposed explanation is that the shared LIFO returns the buffer most recently read by the consumer. [Writer-affinity i9 result](https://github.com/lmmx/mibz2/blob/af23d6889/research/pooled-division/buffer-affinity/README.md)

So “same owner” and “hotter buffer” are not interchange