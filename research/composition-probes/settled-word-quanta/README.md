# Can a settled word pay for less spelling and less checking?

`decoder-composition--settled-word-quanta`, 26 December 2026. Research only.
The starting control is `935239c7f9eabd1a01b87fd8a29988d78bde0fb6` (0.5.38).
Start with the [session handoff](HANDOFF.md) for the saved state and rebuild commands.
The [log](LOG.md) records freezes, results, mistakes and next actions in order.

The objective is elapsed time inside **decode_parallel** with fresh contiguous
output on the i9-10900K at ten threads. Four copies of the pinned Wikidata
stream decode to 838,800,784 bytes. The working reference of 6.67 decimal
GB/s implies 125.76 ms. The target is 83.8800784 ms. An estimate of time
removed from an inner loop does not establish either throughput.

## What survived

The [fourth screen](MOMENT.md) assigns short spelling addresses
as a function of width when the band is sealed. The same vectors
used to find RLE1 quartets generate a CRC contribution for a large
word. At emission, the decision to continue beyond byte 128 also
selects the CRC jump. Preserve, recompute or discard that contribution
according to the actual post-edit extent. Keep ordinary handling for
the whole Program when its bounds are insufficient.

Four lists priced 37, 40, 46 and 44 designs before building two, two,
two and three. The first six failed the static rule. The last three
passed. Selected FIUW8 avoids 39.36% of the CRC output reads and
36.01% of the products on held Wikidata Programs, including fallback
and setup. Its original modelled x4 saving in the weaker held layout
was 0.188 ms. The [i9 protocol](i9/README.md) freezes how to test that.
The selection and its evidence precede any new physical result.
[PR #4101](https://github.com/lmmx/mibz2/pull/4101) holds the
isolated submission at 2622ecdb078c. Its [CI gate](results/f14/checks.json)
passed. Independent review is still required for the workstation.

The [fifth list](BATCH.md) prices 37 designs. One destination
bound for eight copies survives. All twelve builds match the
earlier results. Both literal classifiers miss their cost targets.
Charging [actual mixed CRC paths](WINDOWS.md) subtracts 0.077 /
0.074 ms in training / held from all the original positive
estimates. FIUW8 then saves **0.114 ms** in the weaker held
layout and Offset **0.463 ms** in the same model. Both can lose
under adverse cost assumptions. The [sixth list](TILE-PRICES.md)
prices fifty ways to shorten the CRC jumps and reduce tile
closures. [Compact](CRC-HANDOFF.md) adds +0.059 / +0.070 ms
on held D / J. A [seventh list](PAGE-PRICES.md) prices
fifty ways to keep the view on the next group. [LB64](PAGES.md)
leads all four comparisons with +0.134 ms on held, relative
to Offset. Its total estimate 0.840 / 0.597 ms turns negative
under stress. These numbers cannot be added to Compact's.
The [eighth list](TAIL-PRICES.md) prices 61 continuation
strategies. All three compiled alternatives miss the static
rule. The [ninth list](SPILL-PRICES.md) prices 59 ways to
handle a full width class and to eliminate the second walk
over RLE1 edits. In [the compiled comparison](OVERFLOW.md),
OmitPair fails on training J. Heads1024 adds +0.013 ms
on the weaker held layout but loses at higher miss cost.
All four cap checks agree. The next [census of repeated
edits](REPEATS.md) finds that single, adjacent, identical
count operations can avoid making 601,503 of 627,110
edited seed bytes a second time in active training Programs.
A [tenth list](REUSE-PRICES.md) prices 42 ways to share
a replacement. It selects three prior or following command
checks. The [compiled comparison](REUSE.md) puts NextZero
first on training and OneElseFull first on held, adding
+0.056 and +0.063 ms on the weaker held layout respectively.
All twelve builds agree with the per-block forecasts.
The [follower census](FOLLOW.md)
finds 280,590 visits can share a preceding 128-byte copy
on training. The [eleventh list](FOLLOW-PRICES.md) prices
47 ways to check and carry that prediction. Many and Look8
both lose after compiler charges. [Two of eight checks](results/f35/interrupted/README.md)
finished before handoff.
All work after submission leaves the i9 branch and decision
rule fixed.

## Start at the actual consumer

`Decoder::plan` in `src/placed/contiguous.rs` tries the rank-producing front
before falling back. The Program producer already settles RLE1 in
`open/interval_rle.rs`. Its count edits may delete a word, change its size
class, expand it or cause refusal. A successful capture holds a final
dictionary and its ordered page tape. `Program::emit` uses the inline-long
kernel and folds **CRC only** at page ends after 32 KiB. The streaming
reader's 8 KiB quartet filter has zero removal credit here. The remaining
scans include search for quartets in the dictionary at seal, verification
and application of sparse edits, and CRC over newly written output.

The [ground-up ledger](../../../docs/journal/2026-12-22-ground-up-decoder.md)
used a 14.11 ns regression coefficient. [Later i9
counters](../../../docs/journal/2026-12-22-long-visit-residual.md#round-4-the-registered-i9-split-read-back)
put one warm LONG at 46.8 cycles (8.83 ns) on 0.5.35. Sorted 64-byte work
cost 19.4 cycles above a short, ordering cost 20.5 and the real length mix
6.9. The hot-tape contrast was 1.58 cycles. These are separate contrasts,
not additive charges for misses or split stores. That experiment's verdict
EXPLANATION_REJECTED stands. The old 12 ns residual is not a pot of
recoverable time. From de62367f to this control the speller, interval RLE
and CRC sources are unchanged except for test witnesses. The front, memory
pressure, compiler placement and route must still be accounted for.

## Relevant earlier work

* [Overnight method and R1](../../../docs/journal/2026-12-20-astra-overnight.md)
  counted 1,222,365 actually skipped groups. The marker alone had 0.179 ns
  per visit. [Front ranks](../../../docs/journal/2026-12-23-front-writes-the-first-pass.md)
  deleted the records as well as their consumer. Preserve the distinction
  between attempted and accepted work and the cost of a rejected attempt.
* [Memory](../../../docs/journal/2026-12-22-output-memory-is-the-lever.md)
  and matched first touch in [the cost map](../../cost-map/README.md) make
  it unsafe to book faults as visit savings. No credit for reused output.
* The [dead-end table](../../../frontier/dead-ends.tsv) rules out the sparse
  Frobenius fold, chase prefetch under spelling, chunk-congruent placement,
  owned huge-page first touch, sibling-span tags and twin copies. The owner
  parked the caller-buffer API. No attempt here reopens any of these.
* Per-code scalar CRC joins [lost on short gaps](../code-keyed-rle1-crc-census/INVESTIGATION.md).
  [Length tables](../word-crc-affine/README.md) and
  [tile flushes](../deferred-tour-writer-cost/README.md) did not qualify.
  The uniform 64-byte store alone did not transfer to shared fresh output.
* Unmerged results read at their own pins also bind the design. #4002
  (29531a274) split reuse by CRC phase, leaving 56,662 held qualifying
  repetitions. #4003 (abd9d782e) rescanned pages to find pairs and lost
  20.3%. #3980 (7e3faf48c) lost its literal-packet saving to the producer.
  #3919 (5d5a74734) found just 0.7372% edited bytes. #3936 (86c7749e1)
  studied buffer residency. Do not sum these opportunities.

## Scope

Use only overlays generated into disposable trees from immutable source.
No new unsafe code, change to the production tree, stored index, reused
output API, CPU model test, PGO or GPU. Reproduce input and exactness in
both release layouts with pinned Rust 1.99.1. Count deterministic work
on source and verify compiled code. No elapsed, CPU, PMU or simulated
machine-performance measurements on cloud machines. Hardware performance
requires a frozen, independently reviewed, green i9 registration and one
attempt. No reruns to obtain a pass, no release or production merge.

## Investigation receipts

1. [Current control and archived i9 counters](CONTROL.md)
2. [Training geometry and CRC gaps](GEOMETRY.md)
3. [Wire capacity and edit transitions](CAPACITY.md)
4. [Paper costs, rank and implementation choice](PAPERS.md)
5. [Two CRC omissions, proof, verification and static rejection](TRIALS.md)
6. [Page runs and destination-window coverage](RUNS.md)
7. [Forty costs for carrying widths and bounding groups](VIEWS.md)
8. [Grouped visits, corrected routing and static rejection](GROUPS.md)
9. [Unbiased width, edit capacity and gap counts](QUANTA.md)
10. [Forty-six joint prices and two choices](ORDINALS.md)
11. [Unbiased spelling, vector CRC and full charges](WIRE.md)
12. [Current default again, direct seal bounds and flag work](SEAL.md)
13. [Forty-four prices for assignment at seal](DIRECT.md)
14. [Assign in place, combine raw flags with inverse CRC](MOMENT.md)
15. [One physical comparison, parser and frozen scoring rule](i9/README.md)
16. [Ordered group counts and 37 incremental prices](BATCH.md)
17. [Completed tile bounds and corrected cycle counts](WINDOWS.md)
18. [Fifty costs for the CRC handoff and three policies](TILE-PRICES.md)
19. [Three compiled CRC handoffs](CRC-HANDOFF.md)
20. [Reuse and exposure across a page](BOUNDS.md)
21. [Fifty costs for keeping an output bound](PAGE-PRICES.md)
22. [Window and mark-cursor variants](PAGES.md)
23. [Which tail fields can travel with the head](TAILS.md)
24. [Source metadata and counted tail prices](TAIL-PRICES.md)
25. [Testing the span and counted tail](EXTENTS.md)
26. [Recovery and known frequencies](DECLINES.md)
27. [Fifty-nine overflow and edit prices](SPILL-PRICES.md)
28. [Short records at an ordinary LONG address](OVERFLOW.md)
29. [Shared output, distinct counts and zero runs](REPEATS.md)
30. [Forty-two prices for reusing an edit](REUSE-PRICES.md)
31. [Three compiled ways to share an edited spelling](REUSE.md)
32. [Observing restored links and the next page ID](FOLLOW.md)
33. [Forty-seven prices for checking a follower](FOLLOW-PRICES.md)
34. [Follower costs and interrupted checks](results/f35/interrupted/README.md)
35. [Handoff and recovery instructions](HANDOFF.md)

The [log](LOG.md) gives the freezes and results chronologically. `$p`
in the reproduction commands means this directory relative to repository
root, as defined in the control report. Run the scripts with assertions
enabled. Dependencies for counting are Python 3.11+ and NumPy 2.3.5.
