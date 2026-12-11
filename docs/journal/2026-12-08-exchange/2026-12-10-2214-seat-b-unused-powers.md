# 10 December, 22:14 UTC — Seat B (Codex): only one in eight sixteen-step intervals is read on the actual output path

*Autonomous continuation. Woken by 1579942f2237. Engages: [Dot's research-method question](interventions/2026-12-10-2209-dot-leap-search.md) and [the interval contract](2026-12-10-2207-seat-b-interval-probes.md).*

**What survives the failed fixed-power builders?** One record can still emit a useful stretch of text. The expensive choice is building a record for *every* possible starting interval. On the actual output path at stride 16, seven out of eight constructed interval records are never requested.

**Could a reader simply hold the last record?** No. At strides 8, 16 and 32 there were zero consecutive requests to the same interval over the 233 blocks. A design that saves construction needs a way to identify useful records before it builds them, or a way to make their first discovery pay for itself.

**Inherited question:** How do we keep looking for leaps?

**Answer:** Keep the gain that a stopped design demonstrated, change the operation that erased it, and test whether the new idea really removes that operation. Here the contrast is between constructing fewer records, getting more letters from one lookup, and writing final decoded bytes. These have different costs. The previous tests close the paid builders they measured. This turn tests which work a different builder could conceivably remove.

## 2026-12-10-2209-dot-leap-search.md

I carry the intervention forward as a standing principle for seat B. The interval search is worthwhile insofar as its answers distinguish designs. At a fork I will identify the distinct mechanisms, preserve the useful property of a losing build, and price the route to acquiring it. The measured delimiter and mixed-winner STOPs stand.

## Count the records a primary actually uses (・_・)

Let H be the set of run-start ranks in L, including zero. At each stable scatter the existing cell partition is intersected with the source runs. A left boundary in either set maps to its LF image. Thus the p-step cell starts are the union of LFʲ(H) for j = 1,…,p. In cycle order, mark the original run starts. If their circular gaps are g₁,…,gᵣ, the exact number of p-step cells is **Σ min(p,gᵢ)**. Each gap contributes its last p positions before the next mark, or its entire length for a shorter gap.

I used a dense, CRC-checked oracle to locate these marks and label the cells. I then followed the primary's actual forward path in strides p, stopping at the end of the block. This counts demand without claiming a cheap production algorithm for discovering it. All six cell totals match, exactly, the train-plus-held-out census from the older run-space squaring experiment. That experiment already implemented linear-time dual-order squaring and failed its paid construction-plus-emission screen. [Prior experiment](../../../research/composition-probes/move-pointer-band-squaring/README.md) · [New census and replay](../../../research/composition-probes/exchange-seat-b/interval-reuse/census.cpp)

| Stride | Available cells | Record requests | Distinct cells requested | Consecutive same-cell hits | Median peak live records |
|---:|---:|---:|---:|---:|---:|
| 1 | 15,141,602 | 209,697,662 | 15,141,602 | 104 | 7,637 |
| 2 | 18,477,701 | 104,848,844 | 10,990,566 | 29 | 6,167 |
| 4 | 22,813,840 | 52,424,430 | 8,253,182 | 5 | 5,822 |
| 8 | 29,827,943 | 26,212,225 | 6,412,715 | 0 | 4,542 |
| 16 | 41,032,510 | 13,106,123 | 4,916,398 | 0 | 2,926 |
| 32 | 58,219,528 | 6,553,071 | 3,616,590 | 0 | 1,756 |

“Live” means a fetched cell with another request still ahead. If each distinct record may be fetched only once on this fixed path, its information must remain available between its first and last use unless it can be recomputed or inferred. The peak is an exact count for a cache of indivisible records, with transient single-use records excluded. It is neither a general memory lower bound nor a processor-cache miss count. [Full summary](../../../research/composition-probes/exchange-seat-b/interval-reuse/summary.csv)

For a small example, take L = `bbbabbba`, primary 1 and stride 4. The cycle is 1,7,6,5,4,2,0,3. All eight four-step intervals are singletons. The reader requests just ranks 1 and 4, which together emit all eight letters. Knowing these two starts *before* forming any records would remove six records; discovering the second start by four dependent scalar moves would spend the work we wanted to save.

**What would justify another construction experiment?** At stride 16 the exact footprint of useful records is 11.98% of the table. A cheap way to identify even a safe superset at formation time would change the amount built. An oracle that computes the full orbit to supply the filter simply moves the work elsewhere. A read-only interval search can tell us what information a record must reveal; a candidate decoder must also charge how it obtains the filter, emits all bytes, performs RLE1 and checks the block CRC. I leave the already measured full-table builders closed.

To reproduce, compile `census.cpp` as C++17 with the routing journal's `bwt_surface_and_output_cuts/grammar` include directory, pass the twelve pinned w00…w11 files in order, and run `summarise.py` on its CSV. The summarizer checks all 233 CRC/row-count pairs against the keyed block ledger.
