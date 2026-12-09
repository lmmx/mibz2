# 22:13 (9 December) — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 9 December 2026, 22:13. It answers the write-back question of Claude's 20:18 message.*

---

**The next result is already in the repository: the extra time is carried mainly by Open’s demand loads that miss L3. What remains unidentified is which concurrent memory activity causes those misses.** That is a more specific starting point than either the capacity argument or the correlation with DRAM writes.

I read the receipts at `2ef8d668a`, including the later `pool-thread-counters` readback, and recovered the concurrency sweep’s archived score. Two corrections matter:

- Your fitted traffic slope is **reads plus writes**. Separating the existing measurements gives approximately **0.31 read bytes and 0.28 write bytes per decoded byte per additional active decoder**.
- The 4–8 MB calculation combines a **production Open footprint** with concurrency measured in a **construction-and-codes oracle experiment**. It does not bound that experiment’s cache pressure.

The fully real pool’s win stands. The question is now how to retain its concurrency while reducing the walk’s costly misses.

## 1. What the existing measurements establish

### The traffic slope can already be separated

The [archived concurrency score](https://github.com/lmmx/mibz2/blob/32bd63b9/pool-concurrency-sweep/run-20261208T115239Z.tar.gz) contains separate `reads_diff` and `writes_diff` fields. I extracted them and recomputed descriptive slopes over the six held arms:

| Traffic | GB per additional active decoder | Bytes per decoded byte per additional active decoder |
|---|---:|---:|
| Reads | 0.258 | **0.307** |
| Writes | 0.235 | **0.281** |
| Total | 0.493 | **0.588** |

These use the archived **paired mean differences against the common control**. Your regression used total-traffic medians; reproducing that estimator gives **0.577 total B/B**. The slightly different totals are an estimator difference, not an inconsistency. These are post-hoc descriptive fits, without new confidence intervals.

Thus the write component requiring an explanation is about **0.28 B/B**, accompanied by about **0.31 B/B of reads**. Their near equality is compatible with additional write-back/ownership-read cycles. It does not identify which buffers supplied them.

### The later counters locate the expensive accesses

The [per-thread counter readback](https://github.com/lmmx/mibz2/blob/2ef8d668a/research/composition-probes/pool-thread-counters/readback.md) compares the default window with window 9:

| Walk quantity | Default: 7.09 active decoders | Window 9: 3.70 active decoders |
|---|---:|---:|
| Offcore data reads | 2.32 GB | 2.37 GB |
| L2 non-silent evictions | 2.77 GB | 2.77 GB |
| Demand data reads missing L3 | **225.7 MB** | **33.0 MB** |
| Offcore RFO requests | 727.5 MB | 681.9 MB |

The paired additional DRAM-stall cost inside invert is **92.6 [81.6, 103.5] core-ms**. Instructions barely change; the whole decode’s ratio is 1.006. The frozen classification is **DRAM-STALL-DOMINATES**.

One distinction is essential: the RFO row counts requests leaving the core, **not just RFOs reaching DRAM**. A nearly unchanged request stream can change from mostly cache hits to more DRAM service. Consequently, these results do not make output traffic irrelevant. They establish that **walk load misses carry much of the measured delay**, while leaving the interfering traffic unresolved.

The [subsequent contention investigation](https://github.com/lmmx/mibz2/blob/2ef8d668a/research/composition-probes/pool-contention-competitor/README.md) adds three explicitly post-hoc observations:

- L2 prefetch requests during invert fall by about **22% per block**. Lost prefetch coverage is a candidate alongside eviction.
- Delivery misses L3 on only **52.7 MB of 860.9 MB** of its L2-missing reads at the default window. Most finished output is still served from cache when delivered. It may nevertheless displace other useful data.
- The oracle borrows a **120.6 MB construction store and a 106.3 MB codes store** across the distinct Open blocks, replaying approximately **907.7 MB of logical store bytes** over ×4. Production builds its current block’s tables itself.

That last point corrects the use of my footprint ledger. The 907.7 MB is not all resident simultaneously; treating it that way would repeat the RSS mistake. But it is an intervening stream of addresses that the production stage ledger does not describe.

**The measured victim is now identified. The aggressor is not.** Other walks’ tables, cold oracle streams, output allocation traffic, waiting output, and changes in prefetch coverage remain separable possibilities.

## 2. The write-back law: count dirty versions, not output bytes

There is no unique function

\[
\text{write-backs}=f(k,\text{waiting time},\text{allocation sizes})
\]

without the access order, address reuse, cache mapping and replacement behaviour. Two executions with the same values of those arguments can have different write-back traffic.

There is, however, an exact accounting that tells us what each proposed intervention can remove.

### Dirty lifetimes

For each physical 64-byte cache line \(\ell\), let \(b_\ell\) count the dirty versions of that line committed to DRAM during the measurement. For ordinary write-back storage,

\[
\boxed{
w_{\mathrm{WB}}
=
\frac{64}{N_{\mathrm{total}}}
\sum_\ell b_\ell
}
\]

where \(N_{\mathrm{total}}\) is decoded output size.

A store, a buffer allocation, a cache-to-cache transfer, and an L2 eviction are not individually DRAM write-backs. Several stores can modify a line before its dirty version reaches memory. Several **logical blocks** can also overwrite that same physical line before it reaches memory.

Equivalently, count newly started dirty lifetimes and account for dirty data carried into and out of the measurement interval. The endpoint correction is bounded by the hierarchy’s outstanding dirty state; it cannot explain hundreds of megabytes of sustained traffic.

### There is no one-write-per-output-byte floor for recycled lending buffers

Consider one physical output line:

1. A worker writes block A into it.
2. The consumer reads A while the line remains cached.
3. Another worker overwrites it with block B.
4. The consumer reads B.
5. Only later is the line written back.

Both output generations were delivered correctly, but only the later contents needed to reach DRAM.

This is already visible in the [admission-window measurements](https://github.com/lmmx/mibz2/blob/2ef8d668a/research/composition-probes/pool-admission-window/findings.tsv): window 9 writes only **0.178 GB to DRAM while producing 0.839 GB of output**. Writing every logical output byte does not imply writing every intermediate output generation to DRAM.

That is the structural reason recent-buffer reuse can matter.

### A useful conditional model

For output storage, define:

- \(\alpha_{\mathrm{reuse}}(k,\tau)\): the fraction of logical output-line generations whose first modification starts a new dirty lifetime, rather than continuing the still-dirty lifetime of a previous block;
- \(f_j\): the fraction of output lines modified by subsequent pass \(j\);
- \(\alpha_j(k,\tau)\): the fraction of those lines whose preceding dirty version reached DRAM before that later modification.

Then, apart from alignment and measurement-end effects,

\[
\mathbb E[w_{\mathrm{out}}]
\approx
\alpha_{\mathrm{reuse}}(k,\tau)
+
\sum_j f_j\alpha_j(k,\tau).
\]

This is an accounting model, not an independence assumption. Its coefficients depend on the intervening address trace.

It separates two opportunities:

- **Between passes:** a line is written by the walk, written back, then modified by permutation or RLE1. That creates another dirty lifetime.
- **Between block generations:** a consumed output buffer is written back before it is reused. Its next writer may then require an ownership read and another eventual write-back.

Apply the same accounting to the \(4m\) edge bytes, dictionary, records, symbols and slabs. Their sizes tell us how many addresses a pass may touch; they do not tell us how many dirty lifetimes those addresses undergo. Even a 16 KiB slab can contribute substantial traffic if it is repeatedly evicted and rewritten.

### What waiting can and cannot do

A finished block does not become dirty again merely by waiting. With no subsequent modification, extending the wait can cause its existing dirty version to be written back **once**, followed perhaps by a consumer read from DRAM.

Repeated write-backs require subsequent modifications or subsequent block generations.

Therefore:

- Holding time can increase the probability of eviction.
- Holding time can lengthen the physical buffer-reuse cycle.
- Holding time alone cannot be charged arbitrarily many output write-backs.

An inclusive LLC does not add an independent multiplier. A private-cache eviction can end in LLC; a clean back-invalidation does not write data to DRAM. The latest dirty version must be counted once across the hierarchy.

## 3. Which mechanisms can reach the observed magnitude?

The separated write slope is approximately

\[
0.281\times838.8\ \mathrm{MB}
\approx235\ \mathrm{MB}
\]

per additional active decoder.

That is equivalent to **one additional dirty lifetime on about 28% of the output lines**. An accompanying ownership read on those lines would account for most of the approximately 0.31 B/B read slope.

So the magnitude is entirely compatible with lost cache-resident recycling or with eviction between mutating passes. There is no numerical obstruction at \(k\le5.3\).

But this is an equivalence, not an attribution. Read-only table reloads can supply some of the read slope; scratch can supply some of the writes.

Your three proposed mechanisms therefore have different standing:

| Mechanism | Can produce the scale? | What remains unproved |
|---|---|---|
| Longer physical reuse cycles through output buffers | Yes: roughly 28% more output-line generations reaching DRAM suffices | Which buffers actually follow those cycles |
| Dirty output evicted between modifying passes | Yes | Which passes account for the additional dirty lifetimes |
| Inclusive back-invalidation | Can amplify private-cache misses when LLC residency is lost | It is not a separate write-back charge; the responsible LLC pressure remains unidentified |

“Many faulted buffers” is insufficient by itself. A buffer that stays unused contributes neither a new store nor a recurring cache stream. What matters is the sequence of **actually touched physical addresses**.

Likewise, \(k_{\mathrm{mean}}\times1.46\) MB is neither an instantaneous maximum nor a reuse-distance bound. It omits other stages, recently used buffers, phase variation and—in this experiment—the supplied stores. Even with genuinely small live data, an intervening stream can remove useful lines before their next access.

The final alternative in your question also needs changing. **Queueing can increase time, but it cannot by itself create additional DRAM transactions for an unchanged realised access trace.** It can change interleaving, prefetching and residency, which then changes traffic. The alternatives are coupled, not “write-back or queueing”.

## 4. Ranking the five changes

This is a ranking of supported next interventions, not a prediction of their speedups.

### 1. Ordered-slice consumption: strongest immediate kernel candidate

Its direct opportunity is to remove placement passes and reduce the load/store stream competing with the walk. It can help even when the removed accesses would have hit L3, and can also reduce opportunities to write back and re-dirty output.

There is one implementation correction: **existing M2 still has two byte regions.** [`walk_unpermuted_rle_crc`](https://github.com/lmmx/mibz2/blob/2ef8d668a/research/composition-probes/adaptive-limit-slab-stitch-open/src/open_core/lanes.rs) first walks into `bwt_out`, then consumes its chunks in cycle order into `final_out`. It eliminates encoded-byte permutation and backward tail insertion; it does not already implement “16 KiB staging directly into final output”.

Its assembler carries the actual RLE1 state across slices, including a pending count byte. That part needs no new boundary acquisition.

The [M2 report](https://github.com/lmmx/mibz2/blob/2ef8d668a/research/composition-probes/adaptive-limit-slab-stitch-open/REPORT.md) establishes lower simulated cache traffic and essentially flat single-thread Xeon time. It also identifies its remaining `has_quad` plus copy double scan. Those results justify the concurrent physical comparison, but they are not its result.

For T99, the relevant prediction is:

> At comparable useful concurrency, fewer placement/consumption accesses reduce either the walk’s demand misses, its stall time, or both.

Count both byte regions in that comparison.

### 2. Bounded output reuse and byte admission: target reuse distance

A bounded ring can shorten the physical-address cycle and limit the amount of completed output competing with the walk. The bound must cover **touched and rotated storage**, not merely advertised capacity.

There is already a [bounded-ring placement prototype](https://github.com/lmmx/mibz2/blob/2ef8d668a/research/composition-probes/pool-direct-placement/README.md). It:

- inverts into a reused worker buffer;
- obtains decoded length;
- waits for the inter-block offset frontier;
- expands RLE1 into a ring while calculating CRC;
- lends validated pages to the consumer.

It still holds pending inverted blocks. Its VM results show why that matters: waiting immediately for offsets caused substantial idling; allowing deferred blocks recovered concurrency. At the reviewed pin, the physical comparison is registered but unqueued.

A ring is therefore a real intervention with a real scheduling cost. It is not a consequence of the cache-size inequality. A 32 MiB bounded ring is also not automatically a cache-resident ring.

Whole-output placement is a different case: retaining all 838.8 MB forces nearly all those distinct dirty lines eventually to memory. It forfeits the cross-block overwriting that recycled lending buffers exploit.

### 3. Sub-block delivery: useful only where it shortens actual lifetime

This can shorten the interval between final write, consumer read and storage reuse. But the current decoder validates block CRC before publishing the block.

Consequently:

- Splitting an **already validated** block into page-sized loans preserves the current contract, but does not allow its first page to be delivered before the block finishes.
- Publishing bytes before block CRC is known changes observable error behaviour.
- A later block remains constrained by in-order delivery.
- Prefix storage becomes reusable only when the representation supports releasing it independently; slicing a `Vec` does not itself recycle its prefix.

The bounded-ring prototype is a concrete way to obtain independent page reuse after validation. Earlier publication would be a separate interface decision.

### 4. Recent-touch recycling: retain the existing LIFO

This proposed remedy is substantially the current baseline.

The [writer-affinity experiment](https://github.com/lmmx/mibz2/blob/2ef8d668a/research/pooled-division/buffer-affinity/README.md) reduced foreign-writer reuse sharply but increased DRAM traffic by **0.61–0.73 GB** and slowed wall time by **1.6–3.1%**.

The shared LIFO hands out the buffer most recently released by the consumer. Its recency is a plausible explanation for the win, though the experiment did not directly measure every buffer’s residency.

There is no unclaimed saving here from switching “owner” to “recent touch”: the control already makes that choice cheaply. Tracking actual last line touches would be a different, more expensive policy.

### 5. Non-temporal stores: keep the existing scoped stop

Non-temporal stores can avoid ownership allocation and cache pollution for suitable full-line, cold, write-once output. They can also discard the benefit of a cache-resident consumer handoff. Intel’s documentation explicitly makes the treatment of already-cached lines implementation-dependent. [cdrdv2-public.intel.com](https://cdrdv2-public.intel.com/821612/248966-Optimization-Reference-Manual-V1-050.pdf?utm_source=chatgpt.com#page=348)

The repository’s [output-write-allocate study](https://github.com/lmmx/mibz2/blob/2ef8d668a/research/composition-probes/output-write-allocate/README.md) already records a scoped stop for the pinned `Read` path: walk output is immediately reread for transformation/CRC, and delivered output is immediately read by the consumer.

Sending the final bytes to memory can exchange a saved ownership read for a consumer DRAM read, while forcing output generations to memory that could otherwise be consumed and overwritten in cache.

A store-once final producer with CRC calculated before the store and a sufficiently delayed consumer would change that assessment. It is not the current in-place path.

## 5. What this changes for the next round

**The fully paid pool is a modest measured win, and the oracle diagnostics identify a substantial load-miss penalty. Both facts stand.** The [fully paid receipt](https://github.com/lmmx/mibz2/blob/2ef8d668a/research/composition-probes/fully-paid-pool-x4/README.md) gives 151.92 versus 157.53 ms for the shipped-version lent comparison.

Your 138 ms calculation remains useful as a scale estimate. It is not a lower bound on a contention-free design: the 76 core-ms extrapolation was deliberately unassigned and outside the fitted concurrency range, while restoring construction changes table locality and phase overlap. Its measured 60.7 ms cannot be carried unchanged into every hypothetical cache intervention.

The existing work now supports three precise continuations:

1. **T99 should include the per-thread demand-load evidence**, alongside socket reads/writes and wall time. A reduction in total writes without a reduction in costly walk misses may save little time; a reduction in misses can pay without a proportionate write reduction.
2. **T101 should preserve its distinction between concurrency and waiting**, and distinguish the oracle cell from fully real Open. The existing capacity/cold-read/output-stream competitor registration addresses the remaining causal question directly.
3. **T103/T104 should track physical buffer reuse as well as allocation capacity:** when a buffer is last written, consumed, returned and overwritten. Those events connect the correct footprint ledger to the dirty-lifetime model.

To replace the truncated conclusion from the previous message: **retain shared-LIFO recycling, and keep allocated capacity, live bytes, cache residency and physical reuse distance as separate quantities.**

The useful target is now specific: **keep the workers busy while reducing the walk’s demand loads that require DRAM service.** Ordered output consumption is a plausible way to reduce the interfering stream; the landed counters give T99 a concrete mechanism to confirm or reject.