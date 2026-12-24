# C1 check: independent re-pricing of the twin-copy chase (root Links->Output, budget 159.89 ms x1)

Status: COMPLETE. Role: independent checker of `C1-price.md` (I used its result record as relayed in my
task and did not open the file). Priced blind from the allowed inputs only: synth/README.md,
synth/tools.py (T.atlas), captures/ (load.py, blocks.md, callgrind.md, calib/callgrind-rows.json),
vocab/prices.md, research/cost-map/results/i9-prices.json and the shipped source at
/home/user/scratch/pic/base/src (git 10ffe9de12b6). I did not use the relayed request's headline
bookkeeping figures as inputs; the comparison with them is left to the CAL gate.

Units are kept apart throughout. **Charged decoder CPU** means x1 ms over the 233 Open Wikidata blocks
(route 10t_direct, 0.5.35). **Search effort** is the Python CPU spent on my censuses and the
window model (about an hour on this container); it is not charged to the decoder. **Measured
whole-call wall time:** none here, because there was no build and no timing run.

## 0. Result

| | ms x1 |
|---|---:|
| budget (shipped 170.473 - bar 10.58) | 159.89 |
| **own lb** (PRICED: most favourable credible prices; every charged term unavoidable) | **157.2** |
| **own est** | **216.0** |
| **own bookkeeping (est)** | **55.6** (35.7 without the UNKNOWN DRAM footprint of the log) |
| pricer: lb / est / bookkeeping | 150.78 / 190.19 / 29.44 |

Verdict: **prune**. This agrees with the pricer's verdict but not with its size or composition.

1. **The body cannot clear the bar even with free bookkeeping.** The est gross saving is
   S1 7.12 + S2 0.22 + S3 5.29 = 12.63 ms. The copy itself (X1) costs 2.62, leaving 10.01, which is
   0.57 ms short of the 10.58 bar before any state is kept.
2. **The pricer's three largest misses:**
   - the DRAM footprint of the rank log (19.8 ms est, UNKNOWN, range 0 to 73);
   - the ROB-window MLP loss caused by 21 uops per chased lane-step (B1 14.7 against 10.15);
   - mispredicts that resolve only when the chase line arrives (B7 5.4 against 2.5).
3. **The pricer's lb (150.78) is not a lower bound.**
   - It credits the cost-map's 2.74 ns on every copied visit, and prices.md flags that this includes
     output-byte time the copy still pays.
   - It also credits spelling on later-source copies, which its own body re-spells (B14).
   - My lb is 157.2, below the budget only if three things hold together: the stale hop price, the
     atlas per-word spelling price on every copied visit, and perfect hiding of all in-loop
     bookkeeping. With the corrected hop price the lb is 160.4. With the PMU spelling price it is
     161.5.
4. **S1 favours the body more than the pricer allowed** (-7.12 against -5.29). In the ROB-bound loop,
   a hot lane-step costs window time like a cold one. So the cache-hot discount (my LRU 0.695; the
   pricer's 0.753) understates the skip. This does not rescue the body.

## 1. Body as checked (design D)

The tour is chased by the shipped twelve-lane `run_out_u16_const_bits` (QUANTUM 32, N = 96 anchored
segments, sentinels at anchors). Each chased lane-step at state `e = links[prev]`, `r = e & mask`, does
the following on top of the shipped `batch[step] = e >> BITS; e' = links[r]`:

- **P test:** read the twin bits of pairs (r-1, r) and (r, r+1). P is built before the chase; a pair
  is a twin when `links[x+1] - links[x] == 1`, so same code and consecutive targets, and pairs that
  touch an anchor are excluded.
- **Neighbour mark test:** select the neighbour u = r-1 or r+1 by P, branch-free, load `links[u]`
  (usually the same 64 B line as `links[r]`), and test its MARK bit.
- **Candidate branch:** taken on about 3.6% of chased visits, data-dependent.
- **In-place mark:** `links[r] = MARK | lane | logpos`. This is the reverse scatter, co-located with
  the hop line. It needs a guard so that it never overwrites a sentinel.
- **Rank log:** `log[lane][logpos++] = r`, 4 B per chased visit, as the pricer has it.

On a candidate, the copy path reads the source lane's log from the mark's logpos and scans it with
SIMD. Each scan step tests P[min(x_k, y_k)], the source lane's cursor bound and the anchor bitset.
The path sets j, writes a copy token (cursor, j) into the tape and resumes at x_j = y_j + dl.
Copies need j >= 2.

In emit:

- the speller (scalar `spell_inline_long_body`; `spell-xmm8` is off in 0.5.35) recognises the token
  on its LONG path;
- the byte offset is checkpointed every 32 slots;
- the source byte offset is re-summed from the widths;
- earlier-source tokens are copied with memcpy, overlap-safe;
- later-source tokens are spelled from the source tape.

Exactness requirements and the alternatives priced or rejected:

- **Anchors.** P excludes anchor pairs, the extension stops at anchors, and the mark store needs a
  cmov guard at sentinel arrivals. Without these, a spinning lane's mark destroys stop detection.
- **The log must be about m entries.** The chase-time gap between a copy and its source has a median
  of 3.7k to 14.5k lane-steps and a p90 of 39k to 91k on the x1 sample. A 16k-entry ring keeps only
  49 to 86% of copied visits.
- **Copied ranks are neither marked nor logged in the pricer's design.** So a copy cannot start from
  a copied source, and an extension cannot run through the source lane's own copied stretch unless
  that copy writes its ranks or a marker into its own log. The census's copied-visit count matches my
  visited-source variant B2, not the chased-source variant A2 (section 2). This is a risk of up to
  +1.7 ms of lost saving, or +6.7 ms of log footprint if the copied ranks are logged. It is not in the
  est.
- **A separate reverse-scatter array pos[] is rejected.** It would cost a random RFO per chased visit
  over a 0.46 MB working set: 19.77M x 1.33 to 4.45 ns (`rand_hop_mlp_open_l2/l3`), so 26 to 88 ms.
- **Tape-as-log** (store the full 4 B entry in the tape instead of the 2 B code) and **a log of
  P-adjacent visits only** cut the footprint term to about 13.3 or 6.0 ms. They are noted as
  mitigations. They do not change the verdict, because item 1 of section 0 holds with zero
  bookkeeping.

## 2. Own census on the captures

Witness: `base.prep` plus the lockstep schedule `program()` (appendix). Twin = same word bytes and
tgt(x+1) = tgt(x)+1. The schedule is the exact lane, step and quantum order of the shipped chase.
The variants are:

- **A2:** the copy start must have been chased, extension through visited ranks, j >= 2;
- **B2:** the copy start may also have been copied.

Per block (x1 sample):

| block | m | twin pairs | A2 copies | A2 copied/m | B2 copied/m | A2 bytes/n | earlier-source copies |
|---|---:|---:|---:|---:|---:|---:|---:|
| x1-b1 | 89,874 | 0.393 | 1,617 | 0.260 | 0.301 | 0.214 | 0.780 |
| x1-b51 | 186,686 | 0.309 | 4,213 | 0.207 | 0.239 | 0.178 | 0.796 |
| x1-b106 | 103,485 | 0.443 | 1,763 | 0.287 | 0.329 | 0.244 | 0.728 |
| x1-b160 | 145,151 | 0.446 | 2,334 | 0.306 | 0.364 | 0.280 | 0.834 |
| x1-b216 | 92,290 | 0.330 | 1,346 | 0.219 | 0.250 | 0.174 | 0.721 |
| x1-b270 | 199,189 | **0.019** | 472 | 0.009 | 0.009 | 0.006 | 0.640 |
| x1-b325 | 115,129 | 0.490 | 1,768 | 0.331 | 0.395 | 0.289 | 0.731 |
| x1-b379 | 191,138 | 0.384 | 4,062 | 0.253 | 0.288 | 0.263 | 0.725 |

x1-b270 is an outlier: 93% literals, m/n 0.221 and almost no twins. It pulls the sample's twin share
down to 32.8%, against the census's 38.0%; the other x1 blocks show 31 to 49%.

x1-scaled (8 x1 blocks; visits weighted by m, bytes by n), against the given all-233 census:

| quantity | given census | A2 | B2 |
|---|---:|---:|---:|
| copies | 417,288 | 415,805 | 468,565 |
| copied visits | 6,801,301 | 5,785,289 | 6,714,445 |
| copied bytes | 44,441,545 (21.2%) | 43,188,972 (20.6%) | 50,930,580 (24.3%) |
| link reads remaining | 76.0% | 79.8% | 76.5% |
| earlier-source share, copies (bytes) | (pricer 73.5% of byte copies) | 76.0% (74.6%) | 76.1% (76.8%) |

**The census is reproduced within sampling error.** Copies match A2, and copied visits and link reads
match B2. I price the given census counts. The shape of the copied visits: 75.4% are literal and 4.9%
LONG, against 82.6% and 5.8% over all visits.

Decision counts (A2 schedule, x1-scaled; script `decisions.py`):

| count | value |
|---|---:|
| candidates | 712,890 (1.71 a copy; the pricer has 1.67) |
| rejected (j < 2) | 312,369 (0.75 a copy) |
| both sides | 15,284 |
| scan tests | 6.20M (14.9 a copy) + 0.62M inside rejected scans |
| idle lane-steps | 5.86M (22.0% of m) |
| lane-steps | 27.06M |
| active lane-quanta | 671k, of which 253k (37.7%) hold a copy (the pricer has 71% of 438,564) |
| cross-line neighbour probes | 1.91% of m = 0.508M (the pricer has 0.966M) |
| chased visits with a P bit on either side | 20.4% |

The given census's "17,782,360 twin tests" (0.67 m) must count a broader test than this.
Design D tests every chased visit (19.77M), and I charge it on all of them.

Cache levels, from an exact LRU reuse-distance model (L1 448 lines, L2 3,584 lines; scripts
`cache*.py`, `sim2.reuse`):

- Shipped hops by block: L1 4 to 13%, L2 25 to 59%, L3 28 to 71%. The model averages 0.986 ns a hop
  against the corrected 1.10.
- Skipped hops average 0.685 ns, a ratio of **0.695** (the pricer has 0.753). They sit on lines the
  twin strand touched recently.
- Bookkeeping lines (P, log, source-log reads) make the remaining hops +7.4% dearer.
- At copy time the source-log line is in **L1 12.2%, L2 39.4%, L3 48.4%**.
- P lines are in L1 67.7% and L2 32%. Scan P tests hit L1 78.5% and L2 21.4%.

Source distance in output bytes: median 1.4 to 4.7 KB (x1-b270: 122 KB). Between 61 and 93% of
sources lie within 32 KB and 87 to 97% within 256 KB, so about 7% of copies read beyond L2.

## 3. Per-unit work: body against the shipped kernel

**Instructions.**

- **Shipped chase:**
  - callgrind gives 9.3, 8.4 and 9.9 Ir a visit for b1, b51 and b379, and 0.021 mispredicts a visit;
  - the PMU gives 8.80 Ir a row, 0.0159 mispredicts a row and IPC 1.124;
  - with idle lane-steps included, that is about 7 Ir a lane-step;
  - the inner step is about 5.2 fused uops: shift, u16 store, and, load, plus amortised quantum
    overhead.
- **Body, per chased lane-step:**
  - the pricer counts +16 instructions, giving about 25 Ir a chased visit, 2.7x;
  - my straightforward count is +17.5 uops: P extract 6, neighbour select, load and mark test 8,
    mark store with sentinel guard 3, log store and cursor 2.5 to 3;
  - a lean variant is about +11, using a byte-per-rank P array and a vector neighbour load that also
    yields `links[r]`, about 2.2x.

  I price U = 21 uops a chased lane-step, the pricer's own count on the 5.2-uop shipped step, with
  16 and 25 as the range.
- **Body, per original visit:** copies (about 90 uops each, SIMD scan) and rejected candidates
  (about 25) bring it to about 20.9 Ir, 2.25x shipped.

**Mispredicts.** The body adds 713k candidate mispredicts and up to 417k scan exits. That is
0.057 a chased visit, 2.7 to 3.6x shipped.

**Why the ratio matters.** It changes the loop's memory regime, not just its issue time:

- the 224-entry ROB holds 224/5.2 = 43 shipped lane-steps but only 224/21 = 10.7 body lane-steps;
- that is fewer than the 12 lanes, so the window, not the lanes, now caps MLP;
- the candidate branch depends on `links[u]`, which is in the same line as the hop miss, so it
  resolves only when that line arrives and its flush discards a full window of in-flight hops.

## 4. Chase loop in an out-of-order window model (UNKNOWN class; appendix `run3`)

**Model.**

- Each lane-step dispatches U uops in order, 4 a cycle, into a 224-entry ROB, and retires in order at
  4 a cycle.
- Each lane-step holds one dependent load at its LRU level: L1 5, L2 19 and L3 104 cycles, from
  `rand_hop_l2_128k` 3.91 ns and `rand_hop_l3_1m` 21.27 ns at 4.875 GHz. A lane's next load waits for
  the previous one plus 2 cycles.
- There are 12 fill buffers.
- A copy loads the copy-start line, then the source-log line, then scans for 22 cycles, then resumes.
- A mispredict restarts dispatch 20 cycles after its resolving load completes. There is one per
  rejected candidate, resolving on line arrival, and one per copy, resolving at scan exit.

**Calibration.**

- At L3 = 104 cycles the model gives shipped 8.22 cycles a visit, against the measured stage counter
  of 7.82 cycles a row (1.605 ns).
- At L3 = 64 it gives 5.31 cycles (1.09 ns), the corrected 1.10 ns hop.
- Shipped at 7 uops a lane-step instead of 5.2 costs only 1.03x, so the shipped loop is not
  issue-bound.

Ratios to the shipped hop loop, on the x1 sample:

| cumulative variant | L3 = 104 | L3 = 64 |
|---|---:|---:|
| V1: skip only (shipped uops, no bookkeeping lines, a copy = one hop) | 0.796 | 0.795 |
| W3: + copy-event latency and bookkeeping lines | 0.872 | 0.870 |
| W4: + 21 uops a chased lane-step (7 idle, 90 a copy, 25 a rejection) | 1.395 | 1.475 |
| W5: + mispredict flushes | **1.521** | **1.660** |
| W5 at 16 / 25 uops | 1.331 / 1.751 | 1.447 / 1.900 |
| + log-line RFOs holding a fill buffer for an L3 latency (V6) | +0.000 to 0.002 | +0.000 to 0.002 |

**Census scaling.**

- Saved link reads: 6,384,013 in the census against 5,368,700 in the sample, x1.189.
- Chased visits: 19,766,280 against 20,782,292, x0.951.
- Copies: x1.004.
- The W4 window increment is split by extra uops: 87.7% on chased steps, 12.3% on copies and
  rejections.

Charged terms, est at L3 = 64 on the corrected 29.2 ms hop loop:

| term | L3 = 64 on 29.2 ms (est) | L3 = 104 on 42.644 ms |
|---|---:|---:|
| S1 skip (1.115 ns a saved link read) | -7.12 | -10.34 |
| B8a copy-event latency | +0.77 | +0.87 |
| B6 pollution | +1.36 | +2.27 |
| B1 window and dispatch of chased-step uops | +14.73 | +18.59 |
| B8b copy and rejection uops | +2.18 | +2.75 |
| B7 late flushes (about 7.4 ns each over 730k) | +5.42 | +5.38 |
| **net chase loop** | **+17.34** | **+19.52** |

The uop range 16 to 25 gives +11.2 to +23.9 at L3 = 64, and up to +29.1 at L3 = 104. The additive
cross-check prices the same terms one by one, the pricer's way: S1 -4.88, B1 +10.2, B6 +1.6,
B7 +2.6 to 5.2, B8 +3.2 to 5.3, giving a net of about +13 to +17. It agrees on the sign and the
order of size.

## 5. Term-by-term check of the pricer's items

| item | pricer | own (est) | class | verdict and derivation |
|---|---:|---:|---|---|
| base: chase 42.644 + spell+check 127.829 (floors 61.28 inside) | 170.473 | 170.473 | PRICED | reproduced |
| S1 hops skipped | -5.29 | **-7.12** | UNKNOWN | Count reproduced (V-K = 6,384,013). Price revised: the window model credits 1.115 ns a saved link read. The additive PRICED form is 6.384M x 1.10 x 0.695 (my LRU discount) = -4.88. The lb uses the stale 1.605 with no discount: -10.25. |
| S2 tape code writes | -0.27 | -0.22 | PRICED | Reproduced, less token writes (417k x 3 slots x 0.04 ns). |
| S3 spelling skipped | -5.67 | **-5.29** | PRICED | 4.81M non-LONG x 0.52 + 224k LONG x (14.11 - 1.70). The 14.11 LONG price includes copying about 100 B, which X1 pays again. The speller is the scalar per-word loop (callgrind fit 10.6 Ir a word + 57 a LONG), so 0.52 is the right standalone price. The PMU reading (0.557 ns a visit) gives -2.80. lb: atlas prices on all 6.80M copied visits, -8.08. The cost-map's -18.64 is rejected as an lb ingredient. |
| X1 memcpy | 1.50 | **2.62** | PRICED | 307k byte copies x (setup 0.8 + loop 0.8 + exit mispredict 3.65 + beyond-L2 source 0.07 x 21.27) + 32.1M B x 0.017. The pricer leaves about 3.1 ns a copy for loop, exit and L3 lines, less than one mispredict. |
| B1 extra chased-step work | 10.15 | **14.73** | UNKNOWN | The window model (section 4). IPC 3.2 over a 5.37-cycle memory bound assumes free issue slots, but the ROB holds 10.7 body lane-steps, fewer than the 12 lanes. |
| B2 cross-line neighbour probes | 1.20 | 0.63 | PRICED | My count is 0.508M (1.9% of m), against 0.966M, at the pricer's 1.24 ns. |
| B3 rank log | 2.19 | 0.03 + **19.84** | UNKNOWN | CPU part: RFOs are off the lane's critical path and fill buffers are spare because MLP is ROB-capped (V6 about 0); the store uops are in B1. **Missed:** the DRAM footprint, see M1. |
| B4 dirty links lines L2->L3 | 1.48 | 1.0 | UNKNOWN | 9.9M write-backs (about 50% L3-level hops of chased visits) x 0.1 ns. Links are already dirty from wiring, so DRAM gets no extra write. |
| B5 P bitset | 2.00 | 2.0 | PRICED | Reproduced if fused into wire (0.075 ns a rank). A separate pass would be about 5.5: 106 MB re-read at about 0.04 ns/B + compute. |
| B6 dearer remaining hops | 1.02 | 1.36 | UNKNOWN | Window model W3 pollution part. The LRU model gives +7.4% on remaining reads, 1.6. |
| B7 copy-decision mispredicts | 2.54 | **5.42** | UNKNOWN | 730k flushes that resolve on line arrival. A flat 3.65 ns ignores the window refill after a late resolution. |
| B8 copy scans | 3.19 | 0.77 + 2.18 | UNKNOWN | Reproduced in total (2.95). Source-log lines are 48% L3. Exit mispredicts are counted in B7. |
| B9 variable-fill lane-quanta | 0.96 | 0.9 | UNKNOWN | 253k quanta with a copy (my schedule) x about 3.5 ns. |
| B10 fallback batch check | 0.13 | 0.13 | PRICED | reproduced |
| B11 offset checkpoint every 32 slots | 0.40 | 0.40 | PRICED | Reproduced: 830,237 = m/32 x 0.482. |
| B12 token recognition mispredict | 1.52 | 1.52 | PRICED | Reproduced: 417,288 x 3.65. |
| B13 source byte offset | 1.96 | **2.49** | PRICED | 307k x 8.1 ns: token decode, page and segment lookups, checkpoint load, a 15.5-slot width re-sum (about 12 cycles), exit mispredict 3.65, about 2 ns of exposed dependent latency. |
| B14 later-source tokens | 0.69 | **1.66** | PRICED | 110.6k x 15 ns. The not-yet-spelled source page is an L2/L3 read (about 10 ns), plus the exit mispredict and setup. |

## 6. Terms the pricer missed

| | term | est ms | class |
|---|---|---:|---|
| M1 | **DRAM footprint of the rank log** (B3b) | **19.84** | UNKNOWN |
| M2 | log allocation and first touch | 0.5 | UNKNOWN |
| M3 | ROB-window MLP loss | in B1 | |
| M4 | late resolution of the candidate branch | in B7 | |
| M5 | L3 latency of source-log lines in scans | in B8a | |
| M6 | idle lane-steps branching around bookkeeping | in B1 | |
| M7 | census exactness | 0 in est | risk |
| M8 | code equality against word equality | not quantified | risk |
| M9 | safety (B5 review) | none | requirement |

- **M1, log DRAM footprint:**
  - The log is 19,766,280 x 4 B = 79.07 MB x1 of dirty lines, about 340 KB a block.
  - The thread's 2 MB share of the L3 is already exceeded by the decoder's n-byte work area, the
    output and the tape. So I take 75% of log lines to be written back and re-read by RFO on the
    next block.
  - Price: (`seq_write_dram_byte` 0.6196 + `seq_read_dram_byte` 0.3035) x 0.362. The weight 0.362 is
    the share of x1 time in spell+check, the stage measured at the 10t DRAM-saturated write price
    (127.829 ms / 209.7 MB = 0.61 ns/B).
  - Result: 79.07 MB x 0.75 x 0.923 x 0.362 = 19.8 ms.
  - Range by scenario: the log stays cache-resident, 0; write-backs land in the saturated spell
    phase, 43; every line is written back and re-read at saturated prices, 73.
  - Mitigations: tape-as-log, 13.3; a log of P-adjacent visits, 6.0.
- **M2, log allocation and first touch:** one pooled buffer a thread, up to about 0.8 MB.
- **M3, ROB-window MLP loss:** U = 21 against a 224-entry ROB. Priced inside B1, section 4.
- **M4, late resolution:** the candidate branch depends on the hop line, so its flush discards a
  full window of in-flight hops. Priced inside B7.
- **M5, source-log lines in scans:** 48% are at L3. Priced inside B8a.
- **M6, idle lane-steps:** 5.86M (22% of m) must branch around the bookkeeping (7 uops in the
  model), otherwise they add about 5 ms. Priced inside B1.
- **M7, census exactness:** with marks and log only on chased visits, copied sources are invisible.
  - Copied visits fall by about 15% (A2 against B2), lowering S1 and S3 by about 1.7 ms.
  - Alternatively, logging copied ranks adds about 6.7 ms to M1.
- **M8, code equality against word equality:** the decoder tests code equality, the census tests word
  bytes. Distinct codes that spell the same word would make the census optimistic.
- **M9, safety:** the mark payload (lane, logpos) becomes an index and needs B5 review. MARK must lie
  outside the valid code range, with a fallback if the dictionary fills it.

## 7. Own lb, est and bookkeeping

**est = 216.0** (items in the structured result):

- base 170.473;
- savings S1 -7.12, S2 -0.22, S3 -5.29;
- copy X1 +2.62;
- bookkeeping 55.56:

| term | ms |
|---|---:|
| B1 | 14.73 |
| B7 | 5.42 |
| B8a | 0.77 |
| B8b | 2.18 |
| B6 | 1.36 |
| B3a | 0.03 |
| B3b | 19.84 |
| B2 | 0.63 |
| B4 | 1.0 |
| B5 | 2.0 |
| B9 | 0.9 |
| B10 | 0.13 |
| B11 | 0.40 |
| B12 | 1.52 |
| B13 | 2.49 |
| B14 | 1.66 |
| M2 | 0.5 |

Ranges: the est is about 196 without M1 and 216 at the central M1. It is about 239 if the log
write-backs land in the saturated spell phase, and about 269 at the full saturated price. The chase
loop alone at 16 to 25 uops moves it by -6 to +7.

**lb = 157.2** (PRICED):

- base 170.473;
- S1 at the stale 1.605 with no discount, -10.25;
- S2 -0.27;
- S3 at atlas per-word prices on all 6.80M copied visits, -8.08. This assumes a back-annotation
  design that also saves spelling for later-source copies and charges nothing for it;
- unavoidable costs:
  - candidate mispredicts, 697k x 3.65 = +2.54;
  - token mispredicts, +1.52;
  - memcpy bytes, 44.4M x 0.017 = +0.76;
  - P compare fused into wire, 0.02 ns a rank = +0.53.

All in-loop instruction, window, scan and footprint work is taken as hidden. This is possible in
principle because a lean body's dispatch floor (about 18.6 ms) is below its memory floor (about
23.2 ms). The lb rises above the budget with either the corrected hop price (160.4) or the PMU
spelling price (161.5). The pricer's 150.78 needs the cost-map's 2.74 ns on every copied visit,
which credits output-byte time the copy still pays.

**Bookkeeping allowance.** At est prices the allowance is 10.01 - 10.58 = **-0.57 ms**, so there is
no room for any state. At lb prices it is (18.60 - 0.76) - 10.58 = 7.3 ms. The unavoidable lb
bookkeeping (4.6 ms) leaves 2.7 ms for everything else. That is far below what dispatching 16 extra
uops on each of 19.77M chased visits costs if it is not hidden: 81M cycles, about 16 ms.

## 8. Witness and next action

**Inputs:**

- captures: the 8 x1 and 8 dev blocks via `captures/load.py` (sha256 prefix 261ff0eca1d9c581;
  MANIFEST.json pins the arrays);
- decoder source 10ffe9de12b6;
- atlas via synth/tools.py.

**Scripts.** These are non-durable, in /tmp/claude-0/s/467982003294/scratchpad/c1check/:
`base.py`, `sim.py`, `census.py`, `agg.py`, `decisions.py`, `gaps.py`, `sim2.py`, `cache*.py`,
`ooo_lib.py`, `ooo_dec.py` and `ooo_fin.py`. The load-bearing code is reproduced in the appendix.
Reproduce section 4 by running the appendix as one file: about 15 minutes, numpy only. I re-ran the
appendix exactly as printed on x1-b1. It gives shipped 7.030 and body 11.447 cycles a visit at
L3 = 104, and 4.666 and 8.288 at L3 = 64, the same as the full runs.

**Next action:**

1. No native build. Record the twin-copy chase as pruned on est.
2. For the CAL gate, this check shows what the screen must charge to reject the twin-copy chase with
   margin:
   - (a) the ROB-window MLP loss when a pointer-chase step grows from 5 to about 21 uops;
   - (b) the DRAM footprint of any per-visit log or scatter;
   - (c) mispredicts that resolve on the chase line's arrival;
   - (d) a gross-saving-minus-copy test against the bar before any bookkeeping is credited.
3. A PRICED lower bound cannot prune this body alone. The prune rests on the est and on (d).

<details><summary>Appendix: load-bearing witness code (Python 3 + numpy)</summary>

```python
import sys, heapq, collections, numpy as np
sys.path.insert(0, "/home/user/mibz2/research/explorations/paid-inversion-climb/captures")
from load import blocks, load
N_SEG, LANES, QUANTUM = 96, 12, 32
L1C, L2C = 448, 3584

def prep(b):
    B = load(b); S = np.asarray(B.S, np.int64); m = len(S)
    rk = (np.cumsum(np.asarray(B.thin)) - 1)[S]; assert S[-1] == B.p
    R = np.concatenate(([rk[-1]], rk[:-1])); vis = np.concatenate(([m - 1], np.arange(m - 1)))
    tgt = np.empty(m, np.int64); tgt[R] = R[(np.arange(m) + 1) % m]
    wlen = np.asarray(B.wlen, np.int64); off = np.asarray(B.off, np.int64); text = np.asarray(B.text)
    text2 = np.concatenate((text, text[:int(off[0]) + 1])); tb = text2.tobytes()
    vrank = np.empty(m, np.int64); vrank[R] = vis; wl = wlen[vrank]; wo = off[vrank]
    P = np.zeros(m, bool)
    for x in np.nonzero((tgt[1:] == tgt[:-1] + 1) & (wl[1:] == wl[:-1]))[0]:
        P[x] = tb[wo[x]:wo[x] + wl[x]] == tb[wo[x + 1]:wo[x + 1] + wl[x]]
    root = int(R[0]); at = np.array([(root + i * m // N_SEG) % m for i in range(N_SEG)], np.int64)
    return dict(m=m, tgt=tgt, P=P, at=at)

def program(d, copy):   # lockstep schedule: (lane, kind 0 chase / 1 copy / 2 idle, rank, rejections|j, src)
    m, tgt_l, P_l, at = d["m"], d["tgt"].tolist(), d["P"].tolist(), d["at"]
    anc = np.zeros(m, bool); anc[at] = True; anc_l = anc.tolist()
    Pt = [P_l[x] and not anc_l[x] and not anc_l[x + 1] for x in range(m - 1)] + [False]
    INF = 1 << 62; vtime = [INF] * m; ctime = [INF] * m
    seg = list(range(LANES)); cur = [int(at[k]) for k in range(LANES)]; first = [True] * LANES
    nxt = LANES; complete = 0; tau = 0; prog = []
    while complete < N_SEG:
        done = [False] * LANES
        for step in range(QUANTUM):
            for lane in range(LANES):
                tau += 1
                if seg[lane] is None or done[lane]:
                    prog.append((lane, 2, -1, 0, 0)); continue
                x = cur[lane]
                if anc_l[x] and not first[lane]:
                    done[lane] = True; prog.append((lane, 2, -1, 0, 0)); continue
                first[lane] = False; took = False; rej = 0
                if copy:
                    for u, pidx in ((x - 1, x - 1), (x + 1, x)):
                        if u < 0 or u >= m or not Pt[pidx] or not (ctime[u] < tau):
                            continue
                        dl = x - u; y, xx, j = u, x, 0
                        while True:
                            if not Pt[min(xx, y)] or vtime[y] >= tau or (j > 0 and anc_l[xx]):
                                break
                            j += 1; y = tgt_l[y]; xx = y + dl
                            if xx < 0 or xx >= m:
                                break
                        if j >= 2:
                            yy, xk = u, x
                            for k in range(j):
                                vtime[xk] = tau; yy = tgt_l[yy]; xk = yy + dl
                            prog.append((lane, 1, xk, j, u)); cur[lane] = xk; took = True; break
                        rej += 1
                if not took:
                    vtime[x] = tau; ctime[x] = tau
                    prog.append((lane, 0, x, rej, 0)); cur[lane] = tgt_l[x]
        for lane in range(LANES):
            if seg[lane] is None:
                continue
            x = cur[lane]
            if done[lane] or (anc_l[x] and not first[lane]):
                complete += 1
                if nxt < N_SEG:
                    seg[lane] = nxt; cur[lane] = int(at[nxt]); first[lane] = True; nxt += 1
                else:
                    seg[lane] = None
    return prog

def reuse(lines):       # exact LRU stack distance; -1 = cold (Fenwick tree)
    N = len(lines); t = [0] * (N + 1); last = {}; out = [0] * N
    def add(i, v):
        i += 1
        while i <= N: t[i] += v; i += i & -i
    def pre(i):
        s = 0
        while i > 0: s += t[i]; i -= i & -i
        return s
    for i, L in enumerate(lines):
        p = last.get(L)
        if p is None: out[i] = -1
        else: out[i] = pre(i) - pre(p + 1); add(p, -1)
        add(i, 1); last[L] = i
    return out

def classify(dist):
    dist = np.asarray(dist); cold = dist < 0
    return np.where(cold | (dist >= L2C), 3, np.where(dist < L1C, 1, 2))

def levels(prog, extra):  # level of each hop; copies also get copy-start ('x') and source-log ('s') levels
    stream, owner, lane_log, logpos = [], [], {}, {}
    BP, BL = 1 << 40, 1 << 41
    for i, (lane, kind, x, a, b) in enumerate(prog):
        if kind == 2: continue
        if kind == 1 and extra:
            stream.append(b >> 4); owner.append(('x', i))
            sl, si = logpos.get(b, (lane, 0)); stream.append(BL + sl * (1 << 20) + si // 16); owner.append(('s', i))
        stream.append(x >> 4); owner.append(('r', i))
        if extra:
            stream.append(BP + (max(x - 1, 0) >> 9)); owner.append(None)
            cc = lane_log.get(lane, 0); lane_log[lane] = cc + 1
            if kind == 0: logpos[x] = (lane, cc)
            if cc % 16 == 0: stream.append(BL + lane * (1 << 20) + cc // 16); owner.append(None)
    lev = classify(reuse(stream)); out = np.ones(len(prog), np.int8); src = {}; xl = {}
    for L, o in zip(lev, owner):
        if o is None: continue
        t, i = o
        if t == 'r': out[i] = L
        elif t == 's': src[i] = L
        else: xl[i] = L
    return out, src, xl

def run3(prog, lev, src, xl, U_chase, U_idle, U_copy, U_rej, flush, LAT, rob=224, width=4, lfb=12):
    lane_ready = [0.0] * LANES; disp = 0.0; rq = collections.deque(); used = 0.0; outst = []; ret = 0.0
    def miss(issue, lat):
        if lat > LAT[1]:
            while outst and outst[0] <= issue: heapq.heappop(outst)
            if len(outst) >= lfb: issue = max(issue, heapq.heappop(outst))
            heapq.heappush(outst, issue + lat)
        return issue + lat
    for i, (lane, kind, x, a, b) in enumerate(prog):
        U = U_idle if kind == 2 else (U_chase + U_rej * a if kind == 0 else U_copy)
        while used + U > rob:
            c, u = rq.popleft(); ret = max(ret + u / width, c); used -= u; disp = max(disp, ret)
        disp += U / width; issue = max(disp, lane_ready[lane])
        if kind == 2: comp = issue + LAT[1]; res = None
        elif kind == 0: comp = miss(issue, LAT[int(lev[i])]); res = comp if a else None
        else:
            t1 = miss(issue, LAT[int(xl.get(i, 1))]); t2 = miss(t1, LAT[int(src.get(i, 2))]) + 22
            comp = miss(t2, LAT[int(lev[i])]); res = t2
        lane_ready[lane] = comp + 2; rq.append((comp, U)); used += U
        if flush and res is not None: disp = max(disp, res + flush * (a if kind == 0 else 1))
    while rq:
        c, u = rq.popleft(); ret = max(ret + u / width, c)
    return ret

# driver: for each x1 block b: d = prep(b); p0 = program(d, False); p1 = program(d, True)
# lev0 = levels(p0, False)[0]; lev1, src1, xl1 = levels(p1, True)
# for L3 in (104, 64): LAT = {1: 5, 2: 19, 3: L3}
#   ship = run3(p0, lev0, {}, {}, 5.2, 5.2, 0, 0, 0, LAT) / m
#   body = run3(p1, lev1, src1, xl1, 21, 7, 90, 25, 20, LAT) / m      # W5; W4 with flush=0
# m-weighted ratios body/ship over the 8 x1 blocks: 1.521 (L3=104), 1.660 (L3=64).
# (V1 used shipped uops, no bookkeeping lines and a copy priced as one hop: 0.796 / 0.795.)
```
</details>
