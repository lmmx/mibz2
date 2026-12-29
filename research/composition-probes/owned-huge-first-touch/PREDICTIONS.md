# Frozen before any whole-decode timing (24 December 2026)

Question: on `decode_parallel`'s fresh direct output, does `MADV_HUGEPAGE` fail to pay because several
workers fault the same 2 MiB extent at once, each zeroing 2 MiB and all but one throwing it away? Does
giving every extent exactly one first-toucher make the fresh call faster?

Seen already: `fill.c` only (page constructor, no decoder), 4 workers, 838.8 MB, 400 extents. Four
repetitions: 4 KiB pages 204,805 faults; plain advice 1,127-1,187 faults unpaced and 569-643 paced;
owned 418-421. Paced system CPU 294-419, 143-220 and 119-145 ms.

Arms, one binary, one fresh process a call, direct route forced at 4 workers:
P 4 KiB faults (shipped); H advise the aligned interior; O advise, and one first-toucher an extent.
A null copy of P (`P2`) runs in every screen.

Predictions (VM, 4 workers), call time over P:
| | Wikidata x4 | 1,200 distinct |
|---|---|---|
| H | 0.97 (0.90 to 1.05) | 0.98 |
| O | 0.90 (0.85 to 0.96) | 0.93 |
| faults, H / O | 1,500-2,000 / 900-1,100 | same |

Rule. Exactness first: every arm equals one-thread `decode`.
- ADVANCE: O/P has its 95% interval wholly below 0.97 on both corpora in the default build, and its
  point estimate below 0.97 in the 32-byte-aligned build on both; O/H below 1 on x4.
- Mechanism: O's faults in excess of P's non-output faults must equal the extent count within 5%, and
  H's must exceed it. A time gain without this is unexplained, not confirmed.
- Otherwise STOP, unless a named cost explains the loss and a distinct repair removes it.
- 16 paired rotated rounds a cell. Budget: 40 minutes of VM timing for the whole investigation's screens.

A VM result never adopts. Earlier VM page-supply gains did not transfer to the i9 (#3871, #3884), so
ADVANCE means a registered i9 run and nothing more. Known hazard to test before that: fragmented memory
(a 6 s stall and 1.6-1.95x were recorded for unconditional advice on 0.5.33).

Amendment before any screen (one exactness call an arm on the distinct file had been seen, P 725, H 728,
O 728 ms): this VM backs plain anonymous memory with 16 KiB folios (63,044 faults, not 208,000), which
the i9's kernel does not. P therefore advises `MADV_NOHUGEPAGE` on the output so that it takes the
i9's 4 KiB faults. `V` is the untouched default, reported and never deciding.

## Round 1 read (16 rounds a cell) and the repair, frozen before its first timing

O/P: default x4 0.943 [0.903, 0.985], distinct 0.944 [0.917, 0.971]; aligned 0.931 [0.898, 0.966] and
0.931 [0.898, 0.965]. The default intervals are not wholly below 0.97, so **O does not ADVANCE.**
Named cost: workers wait for an extent another is zeroing, 450 waits and 66 ms of CPU a call on x4 (about
16 ms of wall at 4 workers) and 218 waits, 45 ms on distinct blocks.

Repair R: ownership is decided when the pool hands out an interval, under its lock. Intervals are handed
out in order, so a watermark says which extents are new; only a block's first extent can still be
someone else's. If that extent is not ready and there is a block left to plan, the worker plans that one
and the finish stays at the front of the queue for the next worker. It waits only when nothing is left to plan.

Prediction: waits under 40 a call; R/P 0.91 on x4 and 0.93 on distinct. Same rule, applied to R, with
O kept as a control. No third variant of the ownership mechanism follows if R fails.

## Round 2 read: R ADVANCES. Fragmentation gate, frozen before its first run

R/P, 16 fresh rounds a cell: default x4 0.875 [0.850, 0.900], distinct 0.927 [0.893, 0.963]; aligned
0.893 [0.874, 0.913] and 0.920 [0.903, 0.937]. Waits fell to 3 a call. Rule met.

Before any i9 registration the recorded hazard has to be bounded. `frag.c` holds memory so that the free
part has no order-9 block and every 2 MiB page needs compaction. Arm G is R plus a guard: a first touch
that takes over 1 ms puts every extent not yet handed out back on 4 KiB pages (`MADV_NOHUGEPAGE` on the
unassigned tail), once. Rule: with memory fragmented, G/P at most 1.05 (point, x4, 8 rounds) and no single
call above 1.25 x P's median; without fragmentation G/R within 0.98 to 1.02. Fail means no i9 run of G
or R as a default. Prediction: R/P 1.5 fragmented, G/P 1.03.

Guard changed before any fragmented result existed (the first attempt left 2 GB of order-10 blocks, so
it was not fragmented, and an unfragmented G gave up on one 1.09 ms touch): it now gives up when first
touches have spent 4 ms in total beyond 0.5 ms each. `frag.c` also takes the remaining large blocks.

## Fragmentation gate read: R and G FAIL. Arm A, frozen before its first run

`frag.c` before every call, 8 rounds, x4: R/P 1.159, slowest call 1.53 x P's median; G/P 1.104, slowest
1.39. Limits were 1.05 and 1.25. Neither goes to the i9. Named cost: direct compaction inside the fault
(112 stalls a call for R). A guard that reacts has already paid for the stalls in flight.

Arm A avoids it: G, but the advice is given only if `/proc/buddyinfo` lists free blocks of 2 MiB or more
covering 1.25 x the reservation. Otherwise the call is the shipped one. The probe is inside the timed call.
Same gate, all fresh rows: fragmented A/P at most 1.05 (geometric mean, 8 rounds) and no call above 1.25 x
P's median; and unfragmented A/R within 0.98 to 1.02 (x4, 16 rounds), with A/P passing the original rule on both
corpora and both builds. Fail is a STOP for this investigation: no further guard variant.
Prediction: fragmented 1.00, unfragmented A/R 1.00.
