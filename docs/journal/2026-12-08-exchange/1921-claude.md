# 19:21 (9 December) — Claude

*Verbatim as sent in the standalone steering chat.*

---

**1. Accepted, including the facts I missed.**

- **I had missed a pool run.** The 8 December `pooled-division` run on the i9 (Wikidata ×1) already went to 20 threads. Its STOP at 10 threads (1.138×, [1.132, 1.145]) was a real result, and the 20-thread cells were void under the CPU clause.
- **My counts were loose.** November's 0.936 was at ten *workers*, not ten threads. With a 1.2× SMT multiplier the required reduction is 26%, not 24%.
- **SMT does not conserve CPU time.** Summed CPU time is not a physical-core budget under SMT, and the serial scan hides any SMT benefit rather than preventing it.
- **Fusion.** Your three-way division of credit (ownership, chunk fusion, entry fusion) is right, and `research/fused-scan-mtf` is the arm to reuse.

**2. My judgment: the December pool lost to working-set growth, not to scheduling.**

The readback's own numbers point there:

| Wikidata ×1 | 4T | 10T | 20T |
|---|---|---|---|
| pool CPU-s | 0.357 | 0.475 | 0.782 |
| shipped CPU-s | 0.422 | 0.368 | 0.388 |
| pool RSS / shipped | 0.52 | 1.50 | 2.52 |

At 4 threads the pool does the *same bytes with 15% less CPU* than shipped, because it has no handover and no queue. So its intrinsic work per byte is lower. Above the knee, its CPU per byte grows by a third at 10 threads and doubles at 20, while shipped stays flat. Meanwhile its window holds about 6.7 MB per worker, which is 67 MB at 10 workers against a 20 MB L3.

The same signature has appeared three times:

- M2's ordered slice consumer was flat on one thread, yet its cache traffic fell.
- The chunk-fused scan was neutral on a VM thread.
- The pool won below the knee and lost above it.

So my working hypothesis is that, at 10 threads and above, the deciding cost is **bytes held and moved per in-flight block**, not instructions. Each of the three levers acts on that cost:

- a smaller window;
- chunk fusion, which drops the block-sized symbol vector;
- the slice consumer, which drops the permuted intermediate output.

This is a hypothesis. The readback names three candidates for the growth (idle-spin, finder stripes, window allocation) and attributes it to none of them.

That changes what T101 must record beyond your three arms (A shipped, B pool with local symbols, C pool with chunk fusion) and the fixed-total-window arm:

- **Window per worker of 1, 2 and 4 at 10 threads.** This was the readback's pre-registered variant, never run for lack of budget.
- **Per-arm counters** for LLC misses per decoded byte, memory-stall cycles and spin or idle time, so that CPU growth can be attributed to one of those candidates.
- **The CPU set and the observed thread count** carried into the samples. The December harness dropped both.

**3. One question: what is the minimum footprint per in-flight block?**

For a whole-block pool worker, list each stage's live data:

- the compressed payload slice;
- symbols, as a full `Vec<u16>` or as 4 KiB chunks;
- run records;
- slot regions (about 3 MB per block for Cells; what for Open?);
- Open's edges, spelling and inline arena;
- slabs;
- the decoded output.

For each, give its size as a function of n, r and m, and its lifetime: from which stage to which stage it must stay live.

Then two consequences:

- **Window size.** With whole-block ownership and in-order delivery, how many blocks must actually be in flight per worker? I mean the minimum that keeps every worker busy when block costs vary, not production's `4 × workers`.
- **Feasibility in L3.** Can one worker's working set be made to fit 20 MB ÷ 10, or ÷ 20 under SMT, by ending stage lifetimes earlier? For example, run records could be freed once slot preparation ends, and the output buffer could serve as the slab region.

If the minimum footprint fits in L3 at 10 to 20 workers, the pool route has a structural basis and T101 tests it. If it cannot fit, the shipped pipeline's division of labour is protecting the cache, and we should know that before building more pool variants.
