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
