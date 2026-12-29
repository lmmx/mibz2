# A smaller forward table in the streaming decoder

**The VM screens passed. Physical transfer is unmeasured.** Ten explicit release-reader workers delivered the original journal in 0.8550 times stock elapsed time (95% interval 0.6280–1.1641) and the reserved journal in 0.9215 (0.7477–1.1358). Both include a tie. The reliable finding is space. Peak process RSS fell by 24% and 28% respectively, with upper interval limits below 0.79 for both. Every process retained its complete output. This warrants a physical [exploratory check](PRESSURE.md) before a production port. No change to any shipped reader, scanner, thread count, file-pool gate or MTF front. [#4004](https://github.com/lmmx/mibz2/pull/4004) writes a backward rank table in the MTF front. Here the unchanged front completes its run records first. Every measurement starts a fresh process and records minor faults.

## Physical motivation

The first [#3923 file-pool run](https://github.com/lmmx/mibz2/pull/3923) measured **61.36 to 77.29 ms** wall and 300 to 660 ms aggregate CPU on unchanged text, going from six pinned threads to ten unrestricted. Pattern went from 70.48 to 97.60 ms wall and 395 to 910 ms CPU. Placement and count changed together. [#4031](../fallback-page-links/README.md) verifies those inputs and covers the prior compact tables, demand counters and the older cost map. Its 2 MiB hop boundary does not resolve these candidates. Even this new representation exceeds the 20 MiB model capacity for ten workers together. There is no basis to transfer VM ratios to the i9.

A second #3923 [receipt](https://github.com/lmmx/mibz2/blob/48b850d0d496a4e9b04e40ebe6580c9d447151c8/receipts/bench-stream-pool-gate-i9/20261224T143610Z-51ec555ab35d/evidence.json) arrived after pricing. It used **different text**, 49,619,800 bytes versus the original 48,968,936. With ten unrestricted threads the ordinary pool took 84.030 ms wall and 740 ms CPU there. Holding the back half to six gave 69.691 ms and 465 ms. Pattern has the same original hash and gave 99.832/930 and 83.203/505 ms. These are [descriptive medians](results/context.txt) of twelve rounds. Its receipt says `VERDICT NONE`. The [gate readback](https://github.com/lmmx/mibz2/pull/4036) reports text at 1.178 of the released parallel reader on that placement. [The next scheduling trial](https://github.com/lmmx/mibz2/tree/33bf73d02440cfc490558ff8284661cb4c2cf6c2/research/composition-probes/stream-source-pool/shape) shares six sets of buffers. Neither intervention is in this study. They support looking at simultaneous work. They do not isolate inversion, separate a bandwidth effect from other contention, or measure this code. Keep the original training pin and ceiling.

## Mechanism and price

The backward release walk uses a 32-bit stable LF link with the byte in its low bits. A compact backward walk has to recover that byte or the missing high address bits. The [paid 20-bit](../fallback-page-links/README.md) and [LF16](../../permutation-constructor-probes/lf16-boundary-carry/README.md) stops stand. The latter's code requires a dependent base lookup. This design inverts the orientation. Put the outgoing links of a group with a single emitted letter and a common destination tile into a 64-byte line. Its 30 halfword offsets and four-byte header can be read independently from the current address. Materialize local physical labels one tile at a time from the existing complete run records. Scatter in stable order and expand in place. There is no per-row exception lookup.

[Batched exits](RELAY.md) let every lane advance 30 times between tests. Redirect only saved marks, through a local slot and a shared distance line, then recover the exact segment length. Restore all links before assembly. See the [permutation proof](EXACT.md), [first implementation](forward.rs) and [final difference](strip.patch). Trusted eligible calls use the same 131,072–900,000 row check throughout. Refuse a bad span or reservation and run the ordinary implementation. No new unsafe code.

| Before changing the code | What was charged | Decision |
|---|---|---|
| [Initial freeze](REGISTER.md), e14c74a02 | Matched stock C (fill), E (walk and assembly), total reader T, historical forward E, measured LF16 construction ratio and 0.12 ns per row | [Direct layout stopped](DIRECT.md) without implementation. Three e tiles exceed 65,536 slots, worst 66,016. |
| [Relay freeze](RELAY.md), 2770d5a16 | Reuse measured clocks, add 100 ns per mark and a fixed allocation including tags, scratch and retained TT | [Admitted](PRICE.md) with the 12% forward sensitivity discount. Without it the price misses. Worst e span 65,120. |
| [Paid relay](results/relay-paid.txt), 5e8099b34 | Five fresh serial pairs per corpus on the real reader, complete build and walk | Text C+E 0.991, e 1.248, pattern 1.025. Above 1.10 on e. Stop before streaming. |
| [Final freeze](REPAIR.md), c16fa0ba6 | Inspect the linked loop, price one four-byte header load and a dense tile strip, charge another 0.10 ns per row | With a hypothetical 25% E saving, text 0.878 and e 1.095. One paid comparison, no sweep. |

For fixed measured E the break-even constructor is C₀ + E₀ − E. For 5% whole-reader CPU room subtract another 0.05T. In the [final paired measurements](results/strip-paid.txt) (a69110865), the median text constructor took **150.3 ms** against 149.1 ms at break-even and 120.1 ms at 5%. On e those figures were 240.2, 369.7 and 306.7 ms. The registered test allowed 10% combined overhead for a pressure experiment. Text C+E was 1.003 [0.787, 1.279], e 0.822 [0.639, 1.057], pattern 0.876 [0.755, 1.016]. These results include reservation, label generation, all movement and assembly. Medians and paired ratios answer different questions.

The budget is 32,768 × (64 + 2) bytes for lines and tags, plus 256 KiB for auxiliary work, plus the peak retained ordinary TT (376 bytes on e). The measured heap for links and builder was 2,380,158 bytes before ordinary TT. Charge the entire budget once per eligible block against 4n, then divide the sum by complete delivered bytes. This gives 2.77 versus 4.00 bytes per decoded byte on text, 2.67 versus 3.94 on e and 2.70 versus 4.00 on pattern. These are workspace equivalents. Actual residence includes outputs and retained scratch. Refusals can retain both representations and can cost more than stock.

**No inferred cache miss count.** A regular step reads six logical bytes from one line where stock reads four, and there is extra traffic during construction. The strip [instructions](results/strip-loop.txt) contain both independent loads and one prefetch in 17 instructions. Neither the instruction count nor fewer minor page faults establish an LLC or bandwidth result.

## Fresh streaming comparison

The full [training](results/train.txt), [held](results/held.txt) and [resource](results/all-resources.txt) reports include the stock A/A, serial and six-worker cells and all guard measurements. Ratios below are paired geometric means over fresh processes at ten workers with two-sided 95% log-t intervals. Values below 1 favour strip. Each interval describes one comparison. There is no joint confidence guarantee across the table. The five-logical-CPU Xeon VM has a four-CPU quota. There is no corresponding physical result for this implementation.

| Input | Wall ratio | Aggregate CPU ratio | Peak RSS ratio |
|---|---:|---:|---:|
| #3923 first text | 0.8550 [0.6280, 1.1641] | 0.8690 [0.6640, 1.1374] | 0.7589 [0.7335, 0.7851] |
| Held nested journal | 0.9215 [0.7477, 1.1358] | 0.9138 [0.7504, 1.1127] | 0.7152 [0.6941, 0.7370] |
| English Wikipedia e | 0.9204 [0.8627, 0.9819] | 0.9456 [0.8965, 0.9974] | 0.7798 [0.7310, 0.8319] |
| Registered v, overlap | 0.8668 [0.7743, 0.9704] | 0.9059 [0.8195, 1.0015] | 0.7666 [0.7289, 0.8062] |
| Disjoint Wikipedia | 0.9204 [0.8470, 1.0002] | 0.9240 [0.8511, 1.0031] | 0.7655 [0.7426, 0.7891] |
| 251-byte pattern | 0.7462 [0.6066, 0.9179] | 0.7020 [0.6001, 0.8212] | 0.8011 [0.7988, 0.8034] |
| Shifted 238-byte control | 0.8064 [0.7041, 0.9236] | 0.7669 [0.6434, 0.9142] | 0.8714 [0.8697, 0.8731] |
| Random | 0.9476 [0.8888, 1.0103] | 0.9310 [0.8219, 1.0547] | 1.0123 [0.9862, 1.0391] |
| Wikidata | 0.9973 [0.7991, 1.2447] | 1.0300 [0.9412, 1.1273] | 1.0039 [0.9912, 1.0168] |

* The frozen criteria passed in six training and ten held rounds. There were **702 calls and 64,493,931,384 delivered bytes**. No outlier removal. The independent [audit](results/audit.txt) also compares against the second unmodified process. Stock itself disagrees on six-worker text wall and CPU and ten-worker text CPU. On the held journal at ten, raw wall medians actually go from 447 to 465 ms and CPU medians from 1,695 to 1,700 ms. At six its paired wall point is 1.075 [0.915, 1.262]. We cannot conclude a text speedup or a six-to-ten recovery from these clocks.
* One registered compressed range overlaps e04. Before training clocks or v downloads, [the range audit](STREAM.md) retained that aggregate and added vclean with v12 in place of v04. The two share eleven windows. Only the latter is fully disjoint from prior e, h and u. No tuning on either.
* No selected block on random or Wikidata. Any timing variation there is outside the compact walk. Wikipedia is a separately measured secondary target. The deliberately explicit worker counts isolate the representation from the released planner's decision.

### Does that recover the six-to-ten cost?

[The medians](results/scaling.txt) show the separation that needs testing on the i9. At six and ten explicit workers the same text reader took **377 to 489 ms** on stock, 436 to 623 ms on the identical stock repeat and 376 to 420 ms on strip. CPU rose from 1,445 to 1,850 ms, 1,600 to 2,255 ms and 1,465 to 1,550 ms respectively. Per delivered byte those CPU costs are 29.51 to 37.78 ns, 32.67 to 46.05 ns and 29.92 to 31.65 ns. Peak RSS grew by 32.7, 43.4 and 21.8 MiB.

The held text gives **381 to 447 ms**, 576 to 530 ms and 472 to 465 ms respectively. Here even the two stock series disagree on the sign of the wall and CPU changes. Placement groups were measured separately. This is an after-the-fact description with no cross-placement pairing, no new threshold and no estimate of how many milliseconds of the i9 gap would survive.

## Verification and disposition

[Controls](CONTROLS.md) and [replay](REPLAY.md) cover the exhaustive cases, checked refusals, source identities, every eligible link before and after restoration, complete output, 150-case CRC and error transcripts and the 8,250 matched stage observations. The timed builds have no reference table on a successful call. The two verification builds logged 189 and 190 completed column checks respectively during damage testing. Concurrent workers can be cancelled at different points after an error. Both produced the same full public transcript as stock, down to the second attempted read after an error. So did the release binaries. The replay requires no external data for the archived decisions.

[Additional checks](VALIDATION.md) include a genuine 899,948-row refusal between successful builds, corruption on both sides of a route change, the two failures of the old trace expectations and a separate accounting test. The [mixed stream](results/retained.txt) left 2,380,158 forward bytes and 3,599,824 ordinary link bytes on one worker, even after later successes. Memory can grow on this history.

Only this strip merits the next physical comparison. Preserve the other stops. The [queue card](../../../frontier/claims/forward-psi-i9-queue.toml) is a proposal, and the explicit check in [PRESSURE.md](PRESSURE.md) is exploratory. No acceptance, release or i9 speed claim. A different reviewed production pin, the ordinary complete checks and the physical guardrails would be required before adoption.
