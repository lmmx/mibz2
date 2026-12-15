# Persistent V · Physical invention handoff · 15 December 2026

**The most useful Wikidata result is ready for the production port.** At ten unpinned threads on the i9-10900K, a fresh 839 MB result took 172.30 ms to return, down from 184.06 ms. The first port ran a different worker count. The corrected port now matches the experimental width in an untimed check.

**The largest new speedup is on dense data.** On the Xeon VM, constructing two-byte LF links during move-to-front decoding and reading eight Huffman codes together reduced one-thread random-data wall time by 48%. Records benefited from the LF construction alone. Neither experiment established a Wikidata speedup on this VM.

**Already shipped** · [0.5.30](#what-shipped-in-0530) changes the full-count four-to-seven-worker route. At five pinned threads Wikidata took 72.25 ms instead of 111.05 ms. This release predates both of the above results.

## Where to resume

1. **Keep the corrected width in [#3528](https://github.com/lmmx/mibz2/pull/3528).** The [eight-output check](#port-discrepancy-and-repair) passed at `9efd542c`. The 0.5.31 release investigation owns the port. Verify independent B5 coverage of its integrated allocation and complete the production and release gates on the actual head.
2. **Review [#3527](https://github.com/lmmx/mibz2/pull/3527) first among the dense candidates.** Head `1dff1ff3f9e8b72853e7763c2e8a0fdd2c2f06f0`. Check the [safety argument](https://github.com/lmmx/mibz2/blob/1dff1ff3f9e8b72853e7763c2e8a0fdd2c2f06f0/research/composition-probes/deferred-lf-origin/SAFETY.md), the four actual readers, current baseline and [registered experiment](https://github.com/lmmx/mibz2/blob/1dff1ff3f9e8b72853e7763c2e8a0fdd2c2f06f0/bench/cooperative/bench-deferred-lf-origin-i9.json). Independent B5 and queue fitness remain open. Recheck the live queue, ready tags and receipts before any authorized signal. There is no i9 verdict on this code.
3. **Keep [#3530](https://github.com/lmmx/mibz2/pull/3530) conditional on that readback.** Preserve the crossed comparison with fast LF alone. Recheck the text and records costs. The older [#3505](https://github.com/lmmx/mibz2/pull/3505) and [#3509](https://github.com/lmmx/mibz2/pull/3509) have distinct registered questions. Review their remaining value against the newer controls before spending. [#3510](https://github.com/lmmx/mibz2/pull/3510) retains a failed guard.
4. [Two hosted checks](#what-shipped-in-0530) remain. No new decoder experiment, queue signal or release follows from this note.

## Which work cost the time?

I started from [Persistent III's checkpoint](https://github.com/lmmx/mibz2/blob/c4c9d7e69441f0af8e40f92f492a43cf1074b561/research/inverse-floor/dec15/README.md), the [foundations measurement](https://github.com/lmmx/mibz2/blob/f6c71f8d17e2b7fbe02fc374eeb78326b32c07b6/research/foundations/checkpoint-20261215/record/249-budget.md) and the [decoder](https://github.com/lmmx/mibz2/tree/93b115bb4d762c13f052dc874b8626c327c4bd72/src). The three-worker Wikidata ×4 diagnostic measured 1,850.7 ms summed across workers in 643.7 ms wall time. Spelling already known words into bytes, including evacuation, cost 349 ms. The block scanner cost 291, initial queue work and other inversion 246, endpoint reduction 210, move-to-front (MTF) and runs 205, traversal 163 and wiring 92. These are elapsed worker times from that diagnostic. They cannot be subtracted from the i9 wall clock.

That breakdown left two different problems. On the Open path, charging for **who first writes each output page** changed the ranking of algorithms. On dense blocks, charging for **who constructs the next address** changed it. A smaller table or cheaper scatter often made its producer slower. The successful dense design made one update do both jobs.

Throughout, ratios compare candidate time with its named control. Lower is faster. Brackets give paired 95% intervals. Median times need not divide to the paired estimate. The VM was a Xeon Platinum 8573C guest with four CPUs of quota. It supplied no hardware counter evidence. Timed stages, borrowed buffers, a fresh owned vector and a complete streaming reader answer different questions.

## Whole output on the workstation

The [copier readback](../../frontier/deltas/2026-12-15-whole-pool-parallel-copy-readback.md) showed why faster borrowed reads could leave fresh output unchanged. Extra copiers in a compact pool tied the shipped API on Wikidata ×1 at 10 threads, 0.9962 [0.9802, 1.0125], and cost 11% more CPU. [Direct placement in #3430](../../frontier/deltas/2026-12-15-pool-contiguous-output-readback.md) cut API time to 0.9100 [0.8930, 0.9273] there. It also slowed long text by 6% at 10 threads, used 19% more CPU there and had [allocation pressure failures](../../frontier/deltas/2026-12-15-pool-contiguous-output-pressure.md). That verdict remains REDESIGN.

[The replacement in #3486](../../research/composition-probes/prefix-budget-placement/README.md) sums the smaller charge **for each candidate block**. Short members no longer reserve a full block apiece. Compressed spans and levels also inform scheduling. A fallible zeroed allocation provides one checked destination. Workers borrow disjoint slices. Ambiguity, insufficient space or failure discards the trial and pays for normal recovery. Limits include 24 times compressed size and 1 GiB. The 680 MiB pressure cases, allocation failures, strict Miri and mutation checks passed.

After [independent review](../../frontier/deltas/2026-12-15-review-3486-prefix-budget-placement.md) and [queueing](https://github.com/lmmx/mibz2/pull/3518), both sizes passed the frozen screen. The [full readback and replay](https://github.com/lmmx/mibz2/blob/ad24bdda6393a9b4d9aedfb23f62bb69c7ce0676/research/composition-probes/prefix-budget-placement/I9.md) covers 480 samples in two batches. All hashes matched. Cost was 1,281 of 2,400 seconds. **Do not repeat that run.** Ready pin `efc1abc5cc8e1ccfac9cface62e8a66d3ee22d96`. The [final evidence](https://github.com/lmmx/mibz2/tree/02f06ceb6f2936b5209e15e102db653f9bbeb3b3/bench-prefix-budget-placement-i9) and [#3529](https://github.com/lmmx/mibz2/pull/3529) preserve the decision.

| i9, 10 requested threads | Fresh API ms | Paired API ratio | Output GB/s | Full wall ms including read and hash | CPU ratio | Median peak MiB |
|---|---|---|---|---|---|---|
| Wikidata ×1 | 52.45 → 49.40 | 0.956 [0.941, 0.971] | 4.00 → 4.25 | 81.90 → 79.75 | 0.930 | 249.0 → 266.7 |
| Wikidata ×4 | 184.06 → 172.30 | 0.936 [0.924, 0.948] | 4.56 → 4.87 | 302.50 → 293.40 | 0.857 | 887.5 → 904.5 |

The API won 15/16 and 16/16 pairs. Full wall ratios were 0.978 [0.964, 0.992] and 0.967 [0.958, 0.976]. Long text wall fell 5.5% at 10 threads and 6.2% at 20. Short text still cost 5.6% more CPU and about 17 MiB more peak memory at 10 threads, a 33% increase. The largest adverse peak difference was 27.9 MiB.

### Port discrepancy and repair

At `3ef7ed91`, the port passed the old pool's nine workers into the new planner. The experiment used the pool result for eligibility and passed the requested thread count. The planner caps it at ten including the caller. The witness observed 9 versus 10 at both sizes and both requested widths, 10 and 20. All eight outputs matched. We have no timing estimate for the nine-worker variant.

[The port at 9efd542c](https://github.com/lmmx/mibz2/commit/9efd542c17674586cab82d96cb7c6e305cf9b68a) now passes the request after checking eligibility. I reran the [width witness](https://github.com/lmmx/mibz2/blob/ad24bdda6393a9b4d9aedfb23f62bb69c7ce0676/research/composition-probes/prefix-budget-placement/check_width.py) with only two substitutions, `PIN` set to that full SHA and the integrated expectation changed from 9 to 10. Using the service topology on the VM, all eight calls selected ten and matched the two pinned SHA-256 digests. This verifies width and bytes only. The timing table still belongs to #3486.

### Two ways to move the same cost

- [Output page domains, #3466](../../frontier/deltas/2026-12-15-output-page-domains.md). Giving only the result a large-page hint cut median minor faults from 212,409 to 12,248 on the VM. The through-sum ratio was 0.784 against ordinary allocation, but 1.005 [0.966, 1.046] against the unmodified pool with the process-wide allocator hint. Interior advice split the mapping and broke all three ordinary growth attempts in one arm, costing 2.84×. No port.
- [Frame ownership, #3490](../../frontier/deltas/2026-12-15-frame-owner-placement.md). A signed-displacement repair moves each literal interval at most once and fits the larger of raw and final size. Across 233 large jobs about 51,000 faults moved from copying to inversion. Against a grouped writer reusing scratch, API was 1.002 [0.898, 1.118]. Peak memory fell 2.6%. Keep bounded placement.

## The dense construction that survived

For a byte `c` at occurrence number `j` starting at zero, the Burrows–Wheeler last-to-first map is `LF = C[c] + j`. The final bucket origin `C[c]` is unknown until frequencies are complete. **The occurrence number is already available at selection time.** That difference let us remove an entire intermediate column.

| Step and executable | What changed | What the paid comparison found |
|---|---|---|
| [Recency buckets, #3505](https://github.com/lmmx/mibz2/tree/3949c3e2b9e6b366e2dc81356873011e03c73bb4/research/composition-probes/recency-buckets) | Keep the MTF head separate. A vector of cumulative ends identifies the group losing a byte before the payload arrives. | Public reader, one thread, random 0.744 and records 0.787 vs stock. Four threads 0.850 and 0.880. No resolved primary gain. |
| [Exit distance, #3509](https://github.com/lmmx/mibz2/tree/6672431cec8cfab90df8cbe67ec9a8d4b002f10a/research/composition-probes/lf-stop-distance) | Redirect anchors into short ramps. The final address after 32 steps says where a lane exited. Leave strided chunks in place. | One-thread text RSS fell from 23.87 to 19.13 MiB. Text wall unresolved. Records went from 0.952 in the first series to 1.146 [1.012, 1.298] in the separate memory series. Keep the reversal. |
| [Chronological MTF, #3510](https://github.com/lmmx/mibz2/tree/a1405d9c0828d858d85877c8ba040ed77d635ea8/research/composition-probes/dated-mtf) | Select earlier heads by age with a bitmap, AVX2 and BMI2. Clear one occupied bit and append one byte. | With #3509, one-thread random and records wall 0.660 and 0.711. Four-thread Wikidata failed at 1.105 [1.005, 1.213]. Neither new algorithm ran there. Layout changed, causality unresolved. Stop upheld. |
| [Tiled LF, #3513](../../frontier/deltas/2026-12-15-tiled-lf16.md) | Encode an occurrence page and offset in 16 bits in 32,768-row tiles. Full table 2,162,688 bytes at 900,000 rows. | Construction and inversion CPU 0.866 random and 0.912 records. Text 1.181, including a run-record build at 1.912. Retain the dense encoding. Stop the broader substitution. |
| [Carried LF, #3527](https://github.com/lmmx/mibz2/tree/1dff1ff3f9e8b72853e7763c2e8a0fdd2c2f06f0/research/composition-probes/deferred-lf-origin) | Each live MTF item carries its next occurrence code. Emit and advance it in one operation. Apply the alphabet map and origin once per page. Limit the loop to a tile and a 64-move group to keep endpoints in registers. | Deferring origins alone missed. The combined one-thread reader beat even #3510 plus #3513, 0.904 [0.874, 0.935] random and 0.817 [0.756, 0.883] records. No resolved four-thread advantage over that close control. |
| [Eight seven-bit codes, #3530](https://github.com/lmmx/mibz2/tree/937e509647924946088c008c2e602246873554f4/research/composition-probes/canonical-octet-spans) | Certify a contiguous interval of ordinary seven-bit entries from the real Huffman root. Parallel integer comparisons establish the usable prefix before symbol loads. Stop at the first exception. | Held-out compact scan CPU on random 0.657 [0.626, 0.689]. Scanner alone missed its reader threshold. It cleared the combined test against #3527 on random. |

### Complete reader timings

Default release builds of the public streaming reader on the VM. The two studies each used 24 paired rounds. Compare each arm with its own matched control. Multiplying ratios from separate studies would give the wrong answer.

| Input and threads | #3527 / stock wall | #3530 combined / stock wall | Combined / #3527 within #3530 |
|---|---|---|---|
| Random 1 | 0.636 [0.619, 0.654] | 0.519 [0.488, 0.551] | 0.846 [0.796, 0.900] |
| Random 4 | 0.782 [0.705, 0.867] | 0.619 [0.562, 0.683] | 0.809 [0.728, 0.898] |
| Records 1 | 0.603 [0.584, 0.624] | 0.640 [0.604, 0.679] | 1.051 [0.984, 1.122] |
| Records 4 | 0.781 [0.739, 0.824] | 0.774 [0.704, 0.851] | 1.031 [0.929, 1.144] |

On random, the combined reader went from 658.40 to 342.15 ms at one thread and 253.40 to 156.30 ms at four. CPU ratios were 0.521 and 0.541, median peak RSS ratios 0.760 and 0.756. Combined text wall estimates were 1.059 and 1.068, Wikidata 1.008 and 0.994. All four intervals crossed one. The records rows show why the LF-only control matters.

The #3527 check matched 63,200,162 links and raw bytes across 71 held-out blocks. Eight builds gave 64 full SHA-256 checks and 1,536 timed observations. Five builds matched on 2,274 public output and error cases apiece. Targeted Miri, ten negative controls and 58,866 fuzz cases supplemented those comparisons. The scanner added 33,600 direct trials, 3,462 public differential cases, 32 full preflights and 768 timed observations. On the five-visible-CPU, four-quota VM the library tests needed affinity restricted to CPUs 0–3.

## Where the other designs lost

The following are VM diagnostics unless a row says i9. The linked records pin the executable studies and raw results. Reopen a row only if the proposed change removes the cost in the right column.

| Mechanism | Finding and stopping point |
|---|---|
| [Maximal events and deleted mass, #3461](../../frontier/deltas/2026-12-15-strip-stream-split.md) | Emit one record per maximal run and change the source-to-retained offset only at thick strips. Front plus first pass took 0.928 of shipped time over 233 Open blocks. Paid ×4 through the sum was 0.999 [0.905, 1.102] vs the matched pool. Keep as a strong component control. [Replay path repair](https://github.com/lmmx/mibz2/tree/e9f255e4af2f7f17ead002e5950a1e179af57c16/research/composition-probes/strip-stream-split). |
| [Terminal pop, #3472](../../frontier/deltas/2026-12-15-terminal-pop.md) | Retire final coordinates during endpoint reduction. The diagnostic sum fell from 67.77 to 59.67 ms. Fully consumed ×4 was 0.977 vs the same hinted pool and 1.007 vs paired gap. Borrowed delivery was 1.021. Keep the a6 variant as a control. |
| [OSF page settlement, #3473](../../frontier/deltas/2026-12-15-osf-page-settlement-readback.md) | Verified the earned corrections from #3446 on the i9, 20 pairs, 10 threads, borrowed Wikidata ×4 through EOF. Stock 138.225 ms, earned 134.425 ms, 6.240 GB/s, ratio 0.974 [0.967, 0.982]. With starts supplied, placement alone gave 0.993. The paid combination earned development. |
| [Settlement inside the worker, #3489](../../frontier/deltas/2026-12-15-osf-commit-frontier.md) | Removing grants and mode switches gave 0.998 vs earned. Delaying CRC gave 1.011. Precomputed field powers reduced the isolated fold from 69.086 to 31.425 ms, still above 28.548. Keep the safe cursor. Leave the separate fused spelling and guarded production work to the existing investigations. |
| [Per-run ordinals, #3493](../../frontier/deltas/2026-12-15-retained-rank-events.md) | Independent thin destinations brought scatter to 0.919 vs #3461. Producing the prefixes cost 1.214. Together 1.089. |
| [Delimiter deposit, #3494](../../frontier/deltas/2026-12-15-delimiter-deposit.md) | Supplied rank and width pairs took 0.828 vs #3461. Computing them cost 1.179 overall. Lookahead recovered to 1.007 on repeat. Removing the writeback doubled scatter time. |
| [Dual terminal discharge, #3495](../../frontier/deltas/2026-12-15-dual-terminal-discharge.md) | Seal both final operands when the tagged tails meet. Best charged stage 118.886 ms vs 120.685 with a6 and the same flat producer. Missed the 5% bar. All 26,567,581 arrows matched. |
| [Huffman boundary quotient, #3496](../../frontier/deltas/2026-12-15-huffman-boundary-quotient.md) | Pack eight boundary answers per fixed offset. Unrolling the compiler cut its surcharge from 46.6% to 20.0%. Paid scan still cost 1.242 of stock. Even four uses per header lost. |
| [Residue slots, #3531](../../frontier/deltas/2026-12-15-residue-slots.md) | Provisional positions charge width modulo 32 and cancel phantom charges at thick strips. Packed scatter took 0.857 vs Slot8, MTF 1.232. Joined cost was 1.109 [1.030, 1.194] vs #3461. The first cutoff coverage check failed. Kept it and added 210 targeted cases. |
| [Stationary Huffman exceptions](https://github.com/lmmx/mibz2/tree/7c1f326935d9fa89371b5f121b20b52d968b22a9/research/composition-probes/absorbing-huff-root) | Leave both cursors fixed on an escape so only the last lookup tests it. First four blocks per input, eight rounds, stock and #3499 H controls. Transcripts matched. Wikidata CPU vs stock 1.080 [0.956, 1.219]. Development stopped at handoff. No held-out, malformed-input or public-reader qualification. |

I also [independently reviewed the paired-gap reducer in #3449](https://github.com/lmmx/mibz2/pull/3449#pullrequestreview-6359912986). Across 200,000 random decompositions, 8,061,272 steps matched explicit orders, including self-moves and ties. The review covers one registered diagnostic at `c8134358`. It supplies no performance verdict.

## What shipped in 0.5.30

The release work took the already accepted [#3468](https://github.com/lmmx/mibz2/pull/3468) through [qualification](../../frontier/deltas/2026-12-15-release-0-5-30-pin.md) and [publication](../../frontier/deltas/2026-12-15-release-0-5-30-published.md). When the default decoder keeps all four to seven requested workers it now uses lazy OpenCells. Other measured trims already reached it on the i9. The five-thread pinned comparison against 0.5.29 gave wall 0.649 [0.638, 0.660], CPU 0.611 and peak RSS 0.407. The ordinary eight-count grid omits five.

- [Paired CI](../../frontier/deltas/2026-12-15-release-0-5-30-ci.md) on the four-logical-CPU Xeon gave 178 → 123 ms on Wikidata at four threads. The [i9 recalibration](../../frontier/deltas/2026-12-15-release-0-5-30-recalibration.md) retained all 43 decisions. The [31-cell preflight](../../frontier/deltas/2026-12-15-release-0-5-30-preflight-receipt.md) passed. Both release tags peel to `93b115bb4d762c13f052dc874b8626c327c4bd72`. Crate sources, five wheels and the source archive were verified. The published Linux wheel passed differential and error checks.
- [Three History records, #3522](../../frontier/deltas/2026-12-15-release-0-5-30-history.md) preserve 1,040 successful rows. The [crossover, #3533](../../frontier/deltas/2026-12-15-release-0-5-30-crossover.md) keeps the team thresholds after 400 matching outputs. The separate 118-cell dense-anchor panel had 55 invalid cells. No adoption. The [earlier failures in two 0.5.29 comparisons](../../frontier/deltas/2026-12-15-release-0-5-29-scaling-failed.md) have a [driver-generation diagnosis](../../frontier/deltas/2026-12-15-release-0-5-29-history-root-cause.md). Both comparisons were [re-armed separately](https://github.com/lmmx/mibz2/pull/3532).
- **Still open** · Verify [docs.rs](https://docs.rs/crate/mibz2/0.5.30) and [live History](https://lmmx.github.io/mibz2/benchmarks/history/) from a network with access. Both hosts returned HTTP 403 here. Chromium passed the deployed selector assets locally for fresh and returning profiles, view switches and independent run selection. Record the live results on the two release cards. Follow [wikidata-pq #239](https://github.com/lmmx/wikidata-pq/pull/239) through its own benchmark process before updating its manifest and lock to 0.5.30 or a later published version.

The simplest test for a successor is to name the work that disappears on **both** sides of the handoff. In the two strongest constructions, a worker writes the final destination once, or the selected MTF item already contains the link that the inverse needs. Most of the losing designs had to build another stream to tell the next stage where to write.
