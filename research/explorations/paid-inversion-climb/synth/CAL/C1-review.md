# C1 review: adversarial cost review of the twin-copy chase (root Links->Output, budget 159.89 ms x1)

Status: COMPLETE. Role: adversarial cost reviewer of `C1-price.md` (the pricer) and `C1-check.md` (the
checker), both read in full. Priced blind from the allowed inputs only:
- synth/README.md and synth/tools.py (the atlas);
- captures/ (load.py, blocks.md, callgrind.md);
- vocab/prices.md;
- research/cost-map/results/i9-prices.json (`stage_counters_i9`) and i9-floors.json;
- the shipped source at /home/user/scratch/pic/base/src.

The relayed request's headline bookkeeping figures were not used as inputs, and this review does not
compare against them.

Units are kept apart:
- **Charged decoder CPU** is x1 ms over the 233 Open Wikidata blocks, route 10t_direct, release 0.5.35.
  Every ms figure in the tables is of this kind.
- **Search effort** is the Python CPU of my census and window-model runs: under 30 CPU-minutes on this
  container. It is not charged to the decoder.
- **Measured whole-call wall time:** none. There was no build and no timing run.

## 0. Result

| | ms x1 |
|---|---:|
| budget (shipped 170.473 - bar 10.58) | 159.89 |
| **own lb** (most favourable credible price for every term; unavoidable costs only) | **159.55** |
| **own est** | **213.40** (range about 199 to 232) |
| **own bookkeeping** (est: all state and copy handling the shipped code does not do, excluding the memcpy) | **52.45** |
| pricer: lb / est / bookkeeping | 150.78 / 190.19 / 29.44 |
| checker: lb / est / bookkeeping | 157.2 / 216.0 / 55.56 |

**Verdict: prune.** This agrees with both workers. It rests on the estimate and on a structural test, not on the
lower bound, which sits at the budget.

1. **In both estimates' own numbers, the copy loses time in emit.** The spelling it saves (S3, earlier-source
   copies) is smaller than the token, offset, memcpy and later-source work it adds there:

   | | S3 | X1 + B11 + B12 + B13 + B14 (+ B12b) | emit net |
   |---|---:|---:|---:|
   | pricer | -5.67 | +6.07 | **+0.40** |
   | checker | -5.29 | +8.69 | **+3.40** |
   | this review | -5.08 | +9.80 | **+4.72** |

   So the body's only net saving is on the chase side. That is at most **7.62 ms** at the corrected hop price
   (every skipped hop at 1.10 ns with no cache-hot discount, plus the skipped code writes) and 7.06 at est
   prices. Both are below the 10.58 bar even with free bookkeeping. Neither worker stated this test. It prunes
   the body without using any contested bookkeeping price.
2. **The checker's window model omits three effects, worth +5.2 ms (UNKNOWN):**
   - the 97-entry scheduler and spilled lane registers, +2.3;
   - the front-end redirect before the copy path's first load, +1.7;
   - the lane-active test that lets idle spins skip the bookkeeping, +1.2.

   My central chase-loop ratio is 1.802 of shipped against the checker's 1.660 (L3 = 64).
3. **The priced design does not realise the given census.** With marks and log on chased visits only (V0), a
   copy cannot extend through the source lane's own copied stretch. V0 realises 0.96 of the saved reads and
   copied visits of the variant that also logs copied visits (V1), and the given counts match V1 (0.976 to
   0.981). V0's shortfall costs +0.49 ms on S1 and S3 and +0.20 on B1. The pricer did not charge it; the
   checker listed it as a risk at 0.
4. **The rank log's footprint is 9.0 ms (UNKNOWN, range 3.4 to 19.8), priced at a measured analogue.** That
   is between the pricer's 2.19 (cold-line work only) and the checker's 19.84 (a saturation-weighted DRAM
   price).
   - The analogue is wiring's measured 10t_direct penalty on its pooled 4 B-a-row write stream: +1.68 cycles
     a row over 1t, or 0.086 ns per byte written. 79.07 MB x 0.086 = 6.8 ms.
   - About 2.2 ms is added for the traffic other threads see.
   - The checker's weight assumes the spell phases saturate DRAM writes. The measured spelling write rate is
     about a quarter of the ten-thread write bandwidth.
5. **Missed or underpriced:**
   - first touch of the pooled log, 1.3 (against 0.5 or 0);
   - token dispatch in the speller beyond the bare mispredict, 0.8;
   - tokens inside the 32-slot width re-sum, +0.3 on B13;
   - P patched after the RLE1 dictionary edits, 0.1;
   - the `links`-restore contract of `chase_pages` on every failure path: 0 on valid input, but a
     required cold path.
6. **Neither prior lower bound is credible, and mine sits at the budget.**
   - Both credit skipped hops at the stale 1.605 ns. prices.md says that price overstates any budget that
     credits chase removal by about 13.4 ms.
   - With 1.10 ns and every other term at its most favourable credible price, my lb is **159.55**, 0.34 ms
     under the budget.
   - Reaching it needs all of these at once: a branch-free j >= 2 filter (one mispredict a copy), the
     out-of-order emit E4 at its minimum, all in-loop bookkeeping hidden, a zero log footprint, and the
     atlas per-word spelling prices on every copied visit.
   - It is 163.85 with the PMU visit-work reading, and 156.33 with the stale hop.

## 1. The body as reviewed, and what exactness requires

The body is the pricer's D1, which the checker priced as design D. It runs on the shipped
`run_out_u16_const_bits::<17|18, 12>` (open/out_tail_tour.rs:1606). That kernel's inner step is
`batch[lane][step] = (x >> BITS) as u16; state[lane] = links[x & mask]`. It runs for all twelve lanes,
branch-free, 32 steps a quantum.

- **P:** a twin bitset over ranks, `links[x+1] == links[x] + 1` (same code, consecutive target), with anchor
  pairs cleared. It is fused into wiring.
- **Mark:** the step that loads `links[idx]` writes `MARK<<BITS | slot` back to that entry. The store is
  guarded so it never overwrites a sentinel, and the slot is a dense log index below m.
- **Log:** `log[slot] = idx`, with twin bits, 4 B a chased visit.
- **Probe:** P-gated loads of `links[idx +- 1]`, two mark tests and one candidate branch.
- **Copy:**
  - A SIMD scan of the source's log runs from the source slot while the twin bits hold and the source has
    stepped.
  - The copy needs j >= 2. A token (marker, slot, j) goes into the tape.
  - The lane resumes with one link read at x_j = y_j +- 1.
- **Emit:**
  - Earlier-source tokens become byte copies, located by a byte-offset checkpoint every 32 slots plus a width
    re-sum.
  - Later-source tokens are spelled from the source tape.
  - CRC tiles, RLE1 (carried in the codes) and first touch of the output are unchanged.

| exactness requirement | why | cost here |
|---|---|---|
| a discontinuity marker in the log at each of a lane's own copies (V0), or logging copied ranks (V1) | otherwise a scan walks across the source lane's own copied stretch and copies the wrong visits | V0: +0.49 ms of lost saving (taken). V1: +27 MB of log, about 3 ms |
| MARK and TOKEN code values outside the dictionary | codes are below stop = min(u32::MAX >> bits, 65535). The shipped capture already refuses `o.lens.len() > stop`. The new check must come after `interval_rle::edited_length`, which adds codes | a fallback for full dictionaries: rate UNKNOWN, 0 charged |
| mark payload below m | the chase dereferences `links_ptr.add(e & mask)` unchecked (the SAFETY comment in `chase_pages`), and a malformed tour can reach a marked entry | slots allocated densely per active lane-quantum; needs B5 review |
| sentinel guard on the mark store | finished and idle lanes spin on `links[a]`; overwriting the sentinel breaks `done` and `id * m / N` detection | inside U (2 uops a step) |
| `links` restored on failure | `chase_pages` documents "`links` is restored before returning", and a failed `record` makes `capture` return None so the caller takes another path | rebuild from tape codes and log (a 19.77M-entry scatter) or re-wire, on failure only: 0 on valid input |
| P computed on RLE1-edited codes | `edited_length` edits codes after wiring and before the chase | clear P around edited rows: 0.1 ms |
| mark codes never spelled; `taken` counts copy lengths | `taken == m` and the per-quantum stop search are the shipped fallback triggers | B10 0.13; inside B9 |
| code equality versus word equality | the decoder can test only codes, while the census tests word bytes | risk: savings fall if distinct codes share a spelling |

## 2. Attacks on the two estimates

**A1. The emit side is net negative (structural; section 0, item 1).**
- The best chase-side saving is S1 at 1.10 ns with no discount (7.02), plus S2 at a generous 0.1 ns a code net
  of token writes (0.60). That makes 7.62, below the 10.58 bar.
- At est prices the chase-side saving is 6.84 + 0.22 = 7.06.
- Only with the stale 1.605 does it reach 10.85, clearing the bar by 0.27, and then only if all identification
  work and all copy execution are free.
- Copying the source's u16 codes into the copier's tape on the chase side would leave emit unchanged. That
  removes S3 and the emit costs, but adds a located 2j-byte copy and an exit mispredict to each copy, about
  3 ms. It is no better.
- The distinct dev blocks are worse. Only 65% of their copies have an earlier source (x1: 76%), and they
  average 9.3 visits a copy (x1: 13.2), so per-copy costs weigh more.

**A2. Window-model omissions (B1, B1b, B7).** I re-ran the checker's `run3` verbatim (reproduced: 1.521 at
L3 = 104, 1.660 at L3 = 64) and added three effects in `run5` (appendix):
- **Scheduler (RS, 97 entries).**
  - In my split, 12 of a body lane-step's 21 uops wait on the incoming state and the other 9 on the step's
    own line (mark tests, P logic, candidate).
  - 97 entries therefore hold about 4.6 waiting lane-steps, fewer than the ROB's 10.7.
  - The shipped step keeps about 4 waiting uops, so its 12 lanes fit.
- **Spilled lanes.**
  - The shipped kernel keeps 12 lane states in 12 of the 15 usable GPRs, plus `links_ptr` and the step
    index.
  - The body also needs the P, log and cursor bases, a mark constant and 2-4 temporaries, so about 4 lanes
    spill. I charge +2 uops and +5 cycles of store forwarding on those lanes' chains.
- **Redirect.**
  - `run3` issues the copy path's source-log load when the copy-start line arrives, as if the candidate branch
    had been predicted taken.
  - It is predicted not taken (taken on 3.6-3.9% of chased visits), so the copy path's uops reach the back end
    about 20 cycles after the branch resolves: 417k x 20 cycles = 1.7 ms.
- **Lane-active test (B1b).**
  - The checker gives idle lane-steps 7 uops, which needs a branch around the bookkeeping. That test runs on
    every lane-step, so the active steps pay it too: +1 uop, +1.18 ms.
  - Branch-free idle steps at the full 21 uops would cost +3.0 instead.
  - Idle lane-steps are 22.3% of m: spins on sentinels and the tail of the 96 segments.

Effect: B1 +2.30 (+0.20 for V0's extra chased steps), B7 +1.73, B1b +1.18.

**A3. Census realisation.**
- The given counts sit at V1: saved reads 0.976 to 0.981 of the given; V2 overshoots at 1.14.
- The priced design is V0. It realises 0.96 of V1 on both x1 and dev blocks: 0.936 to 0.941 of the given
  saved reads.
- So both workers credit about 4% more S1 and S3 than their design delivers, or omit the V1 log entries for
  copied visits. Those entries are 6.8M x 4 B = 27 MB, about 2.3-3.1 ms at the footprint price below.
- I charge the cheaper option, V0's shortfall: +0.28 on S1, +0.21 on S3 and +0.20 on B1.

**A4. Log footprint (B3).**
- **Pricer, 2.19:** prices 1.24M cold log lines as cache work. It omits that the dirty log, up to 0.69 MB a
  block, outgrows the thread's 2 MB L3 share together with the n-byte work area, the output and the tape.
- **Checker, 19.84:** 79.07 MB x 0.75 x (0.6196 + 0.3035) x 0.362. The weight 0.362 is spell+check's share of
  the call, applied as if every written-back byte in that share lands on a saturated bus. Measured:
  - spell+check writes 209.7 MB in 127.829 ms, 1.64 GB/s per spelling thread;
  - with 36% of the CPU in spell+check and about 7.5 busy threads, about 2.7 threads spell at a time;
  - so the aggregate output write rate is about 4.4 GB/s, against `seq_write_dram_byte`'s 16.14 GB/s at ten
    threads.

  Saturation is not established, so 19.8 is the high case.
- **Measured analogue.** Wiring's pooled 4 B-a-row stream, the same instructions in all three routes:

  | route | cycles a row |
  |---|---:|
  | 1t | 2.078 |
  | 10t_stream | 2.214 |
  | 10t_direct | 3.759 |

  10t_direct is +1.68 cycles a row over 1t: 0.344 ns a row, 0.086 ns per byte written. The log is
  79.07 MB x 0.086 = 6.8 ms on the writer's side. Other threads see more traffic: prices.md puts about 58 ms
  x1 of spell+check in byte-proportional memory-system time, and a fully evicted log adds about 4-12% to DRAM
  traffic. At 4% that is 2.3 ms.
- Central 9.0 (UNKNOWN). The range runs from 3.4 (half the analogue, nothing for other threads) to 19.8.
- **Mitigation neither priced.** Put the log in a buffer that is dead and already dirty during the chase,
  such as the construction work area, if it is dead then. That removes most of the footprint and the first
  touch (B3 + M2 about 2-3). I did not establish that the area is dead during the chase. It would lower the
  est by about 8 and does not change the verdict.

**A5. First touch of the pooled log (M2).**
- The largest sample block, dev-b126 (m = 231,906), needs 0.744 x m x 4 B = 0.69 MB of log.
- Ten threads x about 0.65 MB, at 0.81 us a 4 KiB page, is **1.3 ms**. The per-page price is the output's
  first touch, 41.34 ms x1 over 51.2k pages.
- The checker had 0.5 and the pricer 0.

**A6. Token dispatch (B12b).** B12 charges one mispredict a token, but the speller still has to route the
token somewhere:
- **On the shared LONG path:** tokens are about 20% of long-path entries (417k against 1.71M LONG words
  x1), so the branch that tells them apart mispredicts on LONG words too: about 0.5M x 3.65 = 1.9 ms.
- **With a separate per-code test:** +1 uop on 26.6M codes, up to 1.4 ms if the memory-bound speller does
  not hide it.
- **With a per-page token list:** the loop exit (that is B12) plus a restart of the hoisted 256-code chunk
  loop, 2-4 ns a token: 0.8 to 1.7 ms.

I charge 0.8 (UNKNOWN, range 0.4 to 1.9).

**A7. Tokens inside the re-sum (B13).**
- The tape holds about 0.63 tokens per 32-slot window.
- About 27% of re-sums cross a token, whose width is not `widths[code]`. Each such crossing costs a branch
  and a side read of the token's byte length.
- That adds 0.3 ms: B13 is 2.8 (pricer 1.96, checker 2.49).

**A8. Cross-line probes (B2).**
- The pricer's design reads both neighbours unconditionally, which touches another line on 2/16 of chased
  visits (2.47M), but it charges 966k ("twin pairs only").
- A P-gated address (cmov) gives 612k at twin fraction 0.3795. That is my V0 census, 1.99% of m.
- 612k x 1.24 ns = **0.76** (the checker has 0.63 at 508k).

**A9. Prior lower bounds.**
- **Pricer, 150.78.** It credits the cost-map's 2.74 ns a visit, which includes byte time a copy still pays
  (prices.md correction). It also uses the stale hop and treats E4 as free.
- **Checker, 157.2.** It uses the stale hop; with 1.10 it is 160.46. It charges one mispredict per candidate,
  where a branch-free j >= 2 filter would allow one per copy. Its later-source credit needs a free
  back-annotation design.
- **Mine, 159.55** (section 5). It adds the unavoidable minimum of E4 (CRC combines), allows the branch-free
  filter and S2's generous price, and uses the corrected hop.

**A10. Where I agree.**
- With the checker's corrections of the pricer:
  - S3: the LONG price includes about 100 B of copying that X1 pays again;
  - X1: an exit mispredict on each byte copy;
  - B7: mispredicts resolve late, on the line's arrival;
  - B14: the source tape page is an L2 or L3 read.
- B5 fused into wire (2.0), B8 (2.95 in total), B9 (0.9), and B10, B11 and B12 are reproduced.

## 3. Own census and window model

**Census** (`rcensus.py`; the exact twelve-lane, 32-step, 96-segment lockstep of the shipped kernel). A twin is
the same word bytes with tgt(x+1) = tgt(x) + 1, and anchor pairs are excluded. Copies need j >= 2. The run
asserts chased + copied = m on every block. Variants:
- **V0:** marks and log on chased visits only, for both the copy start and the extension (the priced design);
- **V1:** the start must have been chased, and the extension may pass through visited ranks (the checker's A2);
- **V2:** marks and log on every visited rank (the checker's B2).

x1 sample (8 blocks, m-weighted, twin fraction 0.3276). The right half is scaled to the population twin
fraction 0.3795:

| variant | copied / m | saved reads / m | copies / m | bytes / n | scaled: copied | saved | copies | bytes | saved vs given (excluding b270, then scaled) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| V0 | 0.2101 | 0.1942 | 0.01588 | 0.1975 | 0.2434 | 0.2250 | 0.01840 | 0.2288 | 0.936 (0.941) |
| V1 | 0.2180 | 0.2025 | 0.01548 | 0.2061 | 0.2525 | 0.2346 | 0.01793 | 0.2388 | 0.976 (0.981) |
| V2 | 0.2530 | 0.2356 | 0.01737 | 0.2432 | 0.2931 | 0.2730 | 0.02013 | 0.2817 | 1.136 (1.142) |
| given (233 blocks) | | | | | 0.2560 | 0.2403 | 0.01571 | 0.2119 | 1 |

V0 counts on the x1 sample:

| count | value |
|---|---:|
| candidates per copy | 1.857 |
| rejected per copy (j = 1: 0.711) | 0.857 |
| both sides per copy | 0.147 |
| scan tests per copy | 17.2 |
| visits per copy | 13.2 |
| bytes per copied visit | 6.03 |
| lane-steps per m | 1.029 |
| idle lane-steps, share of m | 22.3% |
| chased visits with a P bit on either side | 26.8% |
| P-gated probe sides per m | 0.318 |
| cross-line probe sides, share of m | 1.99% |
| active lane-quanta holding a copy | 37.8% |
| copies with an earlier source (visits, bytes) | 75.7% (74.3%, 73.8%) |
| LONG share of copied visits | 4.85% |

Distinct dev blocks (V0): twin 0.336, copied 0.226 of m, copies 0.0244 of m, saved reads 0.202 (V1 0.210, a
ratio of 0.962), earlier-source copies 65.3%, 9.3 visits a copy.

**Window model** (`mymodel3.py`): the checker's `prep`, `program`, `levels` and `run3`, extracted verbatim from
C1-check.md, plus my `run5`. Ratios of time per visit to shipped, 8 x1 blocks, m-weighted:

| variant | L3 = 104 | L3 = 64 |
|---|---:|---:|
| checker W4 (21 uops a chased lane-step, no flushes) | 1.395 | 1.475 |
| checker W5 (with flushes), reproduced | 1.521 | 1.660 |
| checker W5 at 16 / 23 uops | 1.331 / 1.634 | 1.447 / 1.778 |
| plus scheduler (97) and 4 spilled lanes, 21 uops | 1.617 | 1.743 |
| **plus a 20-cycle redirect before the copy path (R5, central)** | **1.655** | **1.802** |
| R5 at 18 / 23 uops | 1.538 / 1.752 | 1.674 / 1.905 |
| R5 with idle lane-steps at the full 21 uops (branch-free idle) | 1.731 | 1.911 |

**Per-unit work against the shipped kernel.**
- **Shipped:**
  - 8.4-9.9 Ir and 0.015-0.021 mispredicts a visit (callgrind.md);
  - an inner lane-step of about 5.2 fused uops (shift, u16 store, and, load, plus amortised quantum work);
  - IPC 1.12 at 10t_direct.
- **Body, per chased lane-step:**
  - about 22 fused uops (range 17-24): the shipped 5.2, plus about 16-18 for the P-gated neighbour addresses
    and loads, two mark tests, the P bits, the candidate combine and branch, the sentinel guard, composing
    and storing the mark, the log store and the cursor, plus 1 for the lane-active test;
  - that is **4.2x** the shipped inner step, about **2.7x** its Ir per chased visit (25 against 9.2), and
    about **2.3x** per original visit once copies (about 90 uops) and rejections (about 25) are included.
- **Mispredicts:** +1 per candidate (0.78M) and +1 per copy scan exit (0.42M) make **0.060 a chased visit, 3-4x
  shipped**. Emit adds one per token, about one per byte copy (memcpy exit) and about one per re-sum exit.
- **Memory:**
  - the written bytes per chased visit triple, from a 2 B code to 6 B;
  - every links line a lane touches is dirtied;
  - +0.031 cross-line probe lines a chased visit;
  - 0.21 source-log lines a copied visit.
- **Time:** the model puts the body's chase loop at **1.80x** the shipped time per visit (L3 = 64). The ROB
  holds 224/21 = 10.7 body lane-steps, fewer than the 12 lanes, and the scheduler holds about 4.6 waiting
  steps, so the window, not the lane count, sets the MLP.
- **Why the ratio is this high:** a visit cannot know whether a later neighbour will copy from it. So the
  mark, the log entry and the probe are paid on all 19.77M chased visits, while the saving falls on the 25.6%
  that are copied.

## 4. State bookkeeping ledger (what keeps the result exact, and where it is charged)

| state | produced | consumed | charged in |
|---|---|---|---|
| P twin bitset (m bits, on edited codes, anchors cleared) | wire pass over 26.57M ranks; patch after the RLE1 edits | two bits at every chased visit, one per scan step | B5, B1 (uops), B6 (lines) |
| in-place mark (MARK code and dense slot) in `links[idx]` | 19.77M guarded stores, dirtying every touched links line | P-gated probes at every chased visit; the source slot at each copy | B1, B4, B2 |
| rank log (rank and twin bits), plus a marker at each own copy | 19.77M x 4 B = 79 MB, plus 417k markers | scans (6.8M copied visits plus 0.78M candidate starts), the resume rank | B1, B3, B8, M2 |
| source-lane fill level | every lane-step | every scan bound | B1, B8 |
| candidate decision | every chased visit (one branch) | the copy path | B7 |
| idle-lane test | every lane-step | skipping the bookkeeping on 22.3% idle steps | B1b |
| copy token (marker, slot, j) | 417k, three tape slots each | emit: branch-out, segment-order test | S2 (net), B9, B12, B12b |
| variable quantum fill; `taken` including copy lengths | 253k lane-quanta holding a copy | page write, `taken == m` | B9 |
| byte-offset checkpoint every 32 slots | 830k stores in emit | 307k byte copies (re-sum, tokens in the window) | B11, B13 |
| later-source tokens | 110.6k | spelled from the source tape | B14 |
| fallback state: code reservation, mark-code batch check, restoring `links` on failure | per block / per batch / on failure only | | B10; 0 on valid input |

The copyable subset is identified with work on the whole set: probes, marks and log entries on every chased
visit, and P over every rank. It is all charged on that set.

## 5. Own est, lb and bookkeeping (`price_review.py`)

**Estimate** (x1 ms; negative is a saving):

| item | class | count x1 | ns each | ms |
|---|---|---:|---:|---:|
| base: chase 42.644 + spell+check 127.829 (floors 61.28 inside) | PRICED | | | 170.47 |
| S1 hops skipped: the checker's window credit, -7.12, x 0.96 for V0 | UNKNOWN | 6,128,652 | -1.115 | -6.84 |
| S2 tape code writes skipped, less token writes | PRICED | 6,801,301 | -0.032 | -0.22 |
| S3 spelling skipped on earlier-source copies, -5.29 x 0.96 | PRICED | 4,828,800 | -1.052 | -5.08 |
| X1 memcpy of byte copies | PRICED | 307,000 | 8.53 | 2.62 |
| B1 chased-step window and dispatch: 14.73 + 2.30 (scheduler, spills) + 0.20 (V0) | UNKNOWN | 19,766,280 | | 17.24 |
| B1b lane-active test on every lane-step | UNKNOWN | 27,060,000 | | 1.18 |
| B7 late-resolving flushes, 5.42, plus the redirect, 1.73 | UNKNOWN | 1,147,000 | | 7.15 |
| B8a copy-event latency | UNKNOWN | 417,288 | 1.85 | 0.77 |
| B8b copy and rejected-candidate uops | UNKNOWN | 417,288 | 5.22 | 2.18 |
| B6 remaining hops dearer (P, log, source-log lines) | UNKNOWN | 26,567,581 | 0.051 | 1.36 |
| B2 P-gated cross-line probes | PRICED | 612,070 | 1.24 | 0.76 |
| B3 rank-log 10T footprint: 6.8 (wiring analogue) + 2.2 (other threads) | UNKNOWN | 19,766,280 | 0.455 | 9.00 |
| B4 dirty links lines written back from L2 to L3 | UNKNOWN | 12,000,000 | 0.1 | 1.20 |
| B5 P fused into wire, plus the RLE1 patch | PRICED | 26,567,581 | 0.079 | 2.10 |
| B9 variable-fill lane-quanta | UNKNOWN | 253,000 | 3.5 | 0.90 |
| B10 fallback batch check of mark codes | PRICED | 19,766,280 | 0.006 | 0.13 |
| M2 first touch of the pooled log | PRICED | 1,600 pages | 810 | 1.30 |
| B11 byte-offset checkpoint every 32 slots | PRICED | 830,237 | 0.482 | 0.40 |
| B12 copy-token branch-out mispredict | PRICED | 417,288 | 3.65 | 1.52 |
| B12b token dispatch structure | UNKNOWN | 417,288 | 1.92 | 0.80 |
| B13 source byte offset, including tokens in the re-sum window | PRICED | 307,000 | 9.12 | 2.80 |
| B14 later-source tokens spelled from the source tape | PRICED | 110,581 | 15.0 | 1.66 |
| **total** | | | | **213.40** |

- **Gross saving:** S1 + S2 + S3 = 12.14. After X1 it is 9.52, so the allowance for all bookkeeping is
  **-1.06 ms**, before any state is kept.
- **Bookkeeping:** 52.45, the rows other than base, S1-S3 and X1. Of that, 29.9 is in the chase loop (B1, B1b,
  B6, B7, B8), 15.4 is other chase-side state (B2-B5, B9, B10, M2) and 7.2 is in emit (B11-B14, B12b).
- **Range:**
  - **about 199 at the low end:** a lean 16-uop step (-5.9), the log in a dead dirty buffer (-7.8) and
    cheaper token dispatch (-0.4);
  - **about 232 at the high end:** 23 uops (+2.4), branch-free idle steps (+1.8), the saturated log
    footprint (+10.8) and the stale-basis window (+3.7).

  Every point in the range prunes.

**Lower bound** (PRICED). Most favourable credible price for each saving; only unavoidable costs:

| term | ms |
|---|---:|
| S1: given census, 6,384,013 saved reads at the corrected 1.10, no discount | -7.02 |
| S2: 0.1 ns a 2 B code, net of the token writes | -0.60 |
| S3: atlas per-word prices on all 6.80M copied visits (later-source copies through E4) | -8.08 |
| one copy-decision mispredict a copy (branch-free j >= 2 pre-filter) | +1.52 |
| one token mispredict a copy in emit | +1.52 |
| memcpy bytes, 44.4M x 0.017 | +0.76 |
| P compare fused into wire, 0.02 ns a rank | +0.53 |
| E4 per-segment CRC combines, 96 x 233 x 20 ns | +0.45 |
| **lb** (from 170.473) | **159.55** |

- With the stale hop price it is 156.33. That price is not credible: prices.md says it overstates chase
  removal by about 13.4 ms.
- With the PMU visit-work reading for spelling (0.557 ns a copied visit) it is 163.85.
- It is reached only if the whole in-loop bookkeeping (about 17 extra uops on 19.77M visits) is hidden,
  which the window model contradicts: it puts the chase-loop bookkeeping at 29.9 ms. The log footprint must
  also be zero.

## 6. Verdict and calibration notes for the price screen

**Prune.** The est is 53.5 ms over the budget. The lb reaches the budget only if every favourable assumption
holds at once, and even then it saves the bar with a 0.34 ms margin. The structural test fails as well: the
chase side can save at most 7.62 ms at the corrected hop price, and the emit side loses at est prices in all
three pricings. No native build is warranted.

For the screen:
1. **Test net of the copy before any bookkeeping.** Gross saving minus the copy's own execution, in the stage
   where that execution lands, must reach the bar at est prices. A screen that credits gross spelling (S3)
   without the token, offset and memcpy work in emit rediscovers the phantom winner.
2. **Price skips at the corrected hop price** (1.10 ns) in the lb. The stale 1.605 gave both workers' lbs
   their margin under the budget.
3. **Model the window.** When a latency-bound step grows from about 5 to about 21 uops, price the ROB and the
   97-entry scheduler against the lane count, spilled lane registers, mispredicts that resolve on the miss
   line, and the redirect before a dependent copy path. An issue-slot (IPC) argument underprices this by
   about 2x (pricer B1 + B7: 12.7; here: 25.6).
4. **Price per-visit logs and scatters at 10T.** Use a measured 10T write-stream penalty (wiring at
   10t_direct: 0.086 ns a byte written), and add first touch of the pool. A saturation-weighted DRAM price is
   the high case, and an L1 store price is not a cost.
5. **Check the census against the design.** The given counts match a design that logs copied visits (V1);
   the priced design realises 0.96 of them.
6. **Charge identification on the whole set,** including idle lane-steps (22.3% of m). The census's 17.78M
   P-set tests are a subset of the 19.77M branch-free probes, not the count to charge.

## 7. Evidence classes

- **PROVED:** nothing.
- **PRICED:**
  - the given census counts;
  - my capture census (V0, V1, V2 on 8 x1 and 8 dev blocks);
  - S2, S3, X1, B2, B5, B10-B14 and M2;
  - every lower-bound term, priced with the atlas (`branch_miss`, `word_copy_le16`, `word_copy_long_exit`,
    `word_copy_chunk32_byte`, `rand_hop_*`) and the i9 stage counters.
- **UNKNOWN:**
  - the window-model terms: S1, B1, B1b, B6, B7 and B8;
  - B3 (the log footprint), B4, B9 and B12b;
  - the corrected-against-stale hop price;
  - the spelling attribution (atlas per-word against the PMU's 0.557 ns a visit);
  - the fallback rate for full dictionaries;
  - twins under code equality rather than word equality.

## 8. Witness and replay

**Inputs:**
- the 8 x1 and 8 dev capture blocks, through captures/load.py;
- `T.atlas()` and vocab/prices.md;
- `stage_counters_i9.default` in research/cost-map/results/i9-prices.json: wiring 2.078 / 2.214 / 3.759 cycles a
  row in 1t / 10t_stream / 10t_direct; spelling 7.532 against 20.461 cycles a visit; chase 7.144 against 7.825;
- captures/blocks.md (dev-b126 m = 231,906);
- the shipped source: `run_out_u16_const_bits`, `chase_pages`, `Program::capture` and `record`.

**Scripts** (non-durable copies in /tmp/claude-0/s/467982003294/scratchpad/c1rev/; the load-bearing ones
follow). numpy only:
```
python3 rcensus.py x1 V0,V1,V2 > census-x1.jsonl      # about 7 s
python3 rcensus.py dev V0,V1,V2 > census-dev.jsonl    # about 11 s
# ckmodel.py = the python block of C1-check.md's appendix, verbatim (extraction snippet below)
for b in 1 51 106 160 216 270 325 379; do python3 mymodel3.py $b >> model3-x1.jsonl & done; wait
python3 price_review.py                               # section 5
```
Key outputs are the tables in sections 3 and 5. `run3` reproduced the checker's own W5 figures (1.521 and
1.660) on the same 8 blocks.

`ckmodel.py` is extracted from C1-check.md (its appendix python block, verbatim):
```python
src = open("/home/user/mibz2/research/explorations/paid-inversion-climb/synth/CAL/C1-check.md").read()
blk = src[src.index("<details><summary>Appendix"):]
code = blk[blk.index("```python") + len("```python"):]
open("ckmodel.py", "w").write(code[:code.index("```")])
```

Key raw outputs (8 x1 blocks, m-weighted ratios to shipped; `model3-x1.jsonl`):
```
L3_104 {'ship': 1.0, 'ck_W5_21': 1.521, 'ck_W4_21': 1.395, 'R5_18': 1.538, 'R5_21': 1.655, 'R5_23': 1.752, 'R5_21_noredir': 1.617, 'R5_21_idle21': 1.731}
L3_64 {'ship': 1.0, 'ck_W5_21': 1.66, 'ck_W4_21': 1.475, 'R5_18': 1.674, 'R5_21': 1.802, 'R5_23': 1.905, 'R5_21_noredir': 1.743, 'R5_21_idle21': 1.911}
```

<details><summary>Appendix A: rcensus.py (census, variants V0/V1/V2)</summary>

```python
"""C1 review: independent census of the twin-copy chase on the capture blocks (numpy + python).

Schedule: the shipped twelve-lane chase (N=96 rank anchors at (root + i*m//96) % m, root = rank of p,
L=12 lanes, 32-step quanta, step-major lockstep, a lane takes the next segment at a quantum end).
Twin pair (x, x+1): same word bytes and tgt(x+1) = tgt(x)+1; pairs touching an anchor are excluded.
At a lane-step visiting rank x (not its first visit of the segment's anchor), for each side d the
neighbour u = x+d is a candidate if the pair is a twin and u is a visible source (variant rule).
The copy extends while the pair (x_k, y_k) is a twin and y_k is visible before now; j = copied visits.
A copy needs j >= 2 (j < 2 = rejected candidate). The copier resumes at x_j (one link read).
Variants (what the decoder keeps):
  V0  marks and log on chased visits only: start and extension need chased source ranks;
  V1  marks on chased visits, log also on copied visits: start needs chased, extension visited;
  V2  marks and log on all visited ranks: start and extension need visited source ranks.
"""
import sys
import json
import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/explorations/paid-inversion-climb/captures")
from load import blocks, load  # noqa: E402

NSEG, LANES, Q = 96, 12, 32


def prep(b):
    B = load(b)
    S = np.asarray(B.S, dtype=np.int64)
    m = len(S)
    thin = np.asarray(B.thin)
    rank_of_row = np.cumsum(thin) - 1
    V = rank_of_row[S]                      # rank of the i-th visit in output order (S[0] first)
    assert S[-1] == B.p
    off = np.asarray(B.off, dtype=np.int64)
    wl = np.asarray(B.wlen, dtype=np.int64)
    text = np.asarray(B.text)
    n = B.n
    text2 = np.concatenate((text, text[: int(off[0]) + 2])).tobytes()
    # per rank: word length, output offset, tour index, target rank
    wl_r = np.empty(m, np.int64); wl_r[V] = wl
    off_r = np.empty(m, np.int64); off_r[V] = off
    idx_r = np.empty(m, np.int64); idx_r[V] = np.arange(m)
    tgt = np.empty(m, np.int64); tgt[V] = np.roll(V, -1)
    # word equality for adjacent ranks (byte compare only where lengths match and targets consecutive)
    cand = np.nonzero((tgt[1:] == tgt[:-1] + 1) & (wl_r[1:] == wl_r[:-1]))[0]
    P = np.zeros(m, bool)
    for x in cand.tolist():
        a, c, l = int(off_r[x]), int(off_r[x + 1]), int(wl_r[x])
        P[x] = text2[a:a + l] == text2[c:c + l]
    root = int(V[-1])                       # rank of p (the tour starts there)
    at = [(root + i * m // NSEG) % m for i in range(NSEG)]
    return dict(m=m, n=n, tgt=tgt, P=P, at=at, wl=wl_r, off=off_r, idx=idx_r, root=root)


def run(d, variant):
    m, at = d["m"], d["at"]
    tgt = d["tgt"].tolist()
    wl = d["wl"].tolist()
    off = d["off"].tolist()
    idx = d["idx"].tolist()
    anc = [False] * m
    for a in at:
        anc[a] = True
    P0 = d["P"]
    Pt = [bool(P0[x]) and not anc[x] and not anc[x + 1] for x in range(m - 1)] + [False]
    INF = 1 << 62
    vis = [INF] * m       # visit time (chased or copied)
    chs = [INF] * m       # chase time
    seg_of = [-1] * m
    start_vis = chs if variant == "V0" else (chs if variant == "V1" else vis)
    ext_vis = chs if variant == "V0" else vis
    c = dict(lane_steps=0, idle=0, chased=0, copied=0, copies=0, cand=0, rej=0, both=0,
             scan_tests=0, resume=0, bytes_copied=0, long_copied=0, src_earlier=0,
             src_earlier_visits=0, src_earlier_bytes=0, src_earlier_long=0, src_same_seg=0,
             quanta_active=0, quanta_with_copy=0, chased_Pside=0, chased_Pany=0,
             Pside_xline=0, chased_xline_any=0, tests_all_Pside=0, stop_twin=0, stop_vis=0,
             copied_long_bytes=0, j1=0, j_ge_8=0, j_ge_32=0, visits_Pany=0)
    gaps, dists, js = [], [], []
    seg = list(range(LANES))
    cur = [at[k] for k in range(LANES)]
    first = [True] * LANES
    nxt = LANES
    complete = 0
    tau = 0
    while complete < NSEG:
        done = [False] * LANES
        had_copy = [False] * LANES
        for step in range(Q):
            for lane in range(LANES):
                tau += 1
                c["lane_steps"] += 1
                if seg[lane] is None or done[lane]:
                    c["idle"] += 1
                    continue
                x = cur[lane]
                if anc[x] and not first[lane]:
                    done[lane] = True
                    c["idle"] += 1
                    continue
                first[lane] = False
                pl = Pt[x - 1] if x > 0 else False
                pr = Pt[x]
                if pl or pr:
                    c["visits_Pany"] += 1
                took = False
                best = None
                ncand = 0
                for u, pair in ((x - 1, pl), (x + 1, pr)):
                    if not pair or start_vis[u] >= tau:
                        continue
                    ncand += 1
                    dl = x - u
                    y, xx, j = u, x, 0
                    while True:
                        c["scan_tests"] += 1
                        if not Pt[min(xx, y)] or ext_vis[y] >= tau:
                            if not Pt[min(xx, y)]:
                                st = "twin"
                            else:
                                st = "vis"
                            break
                        j += 1
                        y = tgt[y]
                        xx = tgt[xx]
                        assert xx == y + dl
                    if best is None or j > best[0]:
                        best = (j, u, dl, st)
                c["cand"] += ncand
                if ncand == 2:
                    c["both"] += 1
                if best is not None and best[0] >= 2:
                    j, u, dl, st = best
                    c["rej"] += ncand - 1
                    c["copies"] += 1
                    c["copied"] += j
                    c["resume"] += 1
                    js.append(j)
                    c["j_ge_8"] += j >= 8
                    c["j_ge_32"] += j >= 32
                    c["stop_" + st] += 1
                    byt = 0
                    lng = 0
                    lngb = 0
                    xk = x
                    for k in range(j):
                        w = wl[xk]
                        byt += w
                        if w > 16:
                            lng += 1
                            lngb += w
                        vis[xk] = tau
                        seg_of[xk] = seg[lane]
                        xk = tgt[xk]
                    c["bytes_copied"] += byt
                    c["long_copied"] += lng
                    c["copied_long_bytes"] += lngb
                    gaps.append(tau - vis[u] if vis[u] < INF else -1)
                    ds = off[x] - off[u]
                    dists.append(ds)
                    if idx[u] < idx[x]:
                        c["src_earlier"] += 1
                        c["src_earlier_visits"] += j
                        c["src_earlier_bytes"] += byt
                        c["src_earlier_long"] += lng
                    if seg_of[u] == seg[lane]:
                        c["src_same_seg"] += 1
                    had_copy[lane] = True
                    cur[lane] = xk
                    took = True
                else:
                    c["rej"] += ncand
                    if ncand and best is not None and best[0] == 1:
                        c["j1"] += 1
                if not took:
                    c["chased"] += 1
                    vis[x] = tau
                    chs[x] = tau
                    seg_of[x] = seg[lane]
                    # probes: which sides have a P-twin, and are they on another 16-entry line
                    if pl or pr:
                        c["chased_Pany"] += 1
                    c["chased_Pside"] += int(pl) + int(pr)
                    xl = 0
                    if pl and ((x - 1) >> 4) != (x >> 4):
                        xl += 1
                    if pr and ((x + 1) >> 4) != (x >> 4):
                        xl += 1
                    c["Pside_xline"] += xl
                    if ((x - 1) >> 4) != (x >> 4) or ((x + 1) >> 4) != (x >> 4):
                        c["chased_xline_any"] += 1
                    cur[lane] = tgt[x]
        for lane in range(LANES):
            if seg[lane] is None:
                continue
            c["quanta_active"] += 1
            c["quanta_with_copy"] += had_copy[lane]
            x = cur[lane]
            if done[lane] or (anc[x] and not first[lane]):
                complete += 1
                if nxt < NSEG:
                    seg[lane] = nxt
                    cur[lane] = at[nxt]
                    first[lane] = True
                    nxt += 1
                else:
                    seg[lane] = None
    assert c["chased"] + c["copied"] == m, (c["chased"], c["copied"], m)
    c["m"] = m
    c["n"] = d["n"]
    c["twin_pairs"] = int(sum(Pt))
    c["twin_raw"] = int(d["P"].sum())
    g = np.array([x for x in gaps if x >= 0]) if gaps else np.zeros(1)
    ds = np.array(dists) if dists else np.zeros(1)
    jj = np.array(js) if js else np.zeros(1)
    c["gap_p10_p50_p90"] = [float(np.percentile(g, q)) for q in (10, 50, 90)]
    c["dist_abs_p50"] = float(np.median(np.abs(ds)))
    c["dist_le32k"] = float((np.abs(ds) <= 32768).mean())
    c["dist_le256k"] = float((np.abs(ds) <= 262144).mean())
    c["j_mean"] = float(jj.mean())
    c["j_p50"] = float(np.median(jj))
    return c


if __name__ == "__main__":
    tag = sys.argv[1]
    variants = sys.argv[2].split(",")
    sel = [int(x) for x in sys.argv[3].split(",")] if len(sys.argv) > 3 else None
    for b in blocks():
        if b[0] != tag or (sel and b[1] not in sel):
            continue
        d = prep(b)
        for v in variants:
            r = run(d, v)
            print(json.dumps({"block": f"{b[0]}-b{b[1]}", "variant": v, **r}), flush=True)
```
</details>

<details><summary>Appendix B: compare.py (section 3 census table)</summary>

```python
"""C1 review: section 3 census table (x1 sample, m-weighted, scaled to the population twin fraction)."""
import json, sys
rows = [json.loads(l) for l in open(sys.argv[1] if len(sys.argv) > 1 else "census-x1.jsonl")]
G = dict(copied=6801301 / 26567581, saved=6384013 / 26567581, copies=417288 / 26567581, bytes=44441545 / 209697662)
print("given: copied %.4f saved %.4f copies %.5f bytes %.4f" % (G["copied"], G["saved"], G["copies"], G["bytes"]))
for excl in (False, True):
    for v in ("V0", "V1", "V2"):
        R = [r for r in rows if r["variant"] == v and not (excl and r["block"] == "x1-b270")]
        M = sum(r["m"] for r in R); Nn = sum(r["n"] for r in R)
        s = lambda k: sum(r[k] for r in R)
        tw = s("twin_pairs") / M
        c = s("copied") / M; k = s("copies") / M; by = s("bytes_copied") / Nn
        sc = 0.3795 / tw
        print(("excl270 " if excl else "all8    ") + v,
              "twin %.4f copied %.4f saved %.4f copies %.5f bytes %.4f | scaled copied %.4f saved %.4f copies %.5f bytes %.4f | saved/given %.3f"
              % (tw, c, c - k, k, by, c * sc, (c - k) * sc, k * sc, by * sc, (c - k) * sc / G["saved"]))
```
</details>

<details><summary>Appendix C: mymodel3.py (window model run5; imports the checker's ckmodel.py)</summary>

```python
"""C1 review window-model variant: run4 (RS 97 + spilled lanes) plus a front-end redirect after the
candidate branch: the copy path's source-log load issues `redirect` cycles after the copy-start line
resolves the candidate (the checker's run3 lets it issue at line arrival)."""
import sys, heapq, collections, json
sys.path.insert(0, "/tmp/claude-0/s/467982003294/scratchpad/c1rev")
from ckmodel import prep, program, levels, run3, LANES

def run5(prog, lev, src, xl, U_chase, U_idle, U_copy, U_rej, flush, LAT, dep_chase=9.0, dep_copy=70.0, dep_rej=20.0,
         rs=97, spill_lanes=4, spill_lat=5, spill_uops=2, redirect=20, rob=224, width=4, lfb=12):
    lane_ready = [0.0] * LANES; disp = 0.0; rq = collections.deque(); used = 0.0; outst = []; ret = 0.0
    rsq = []; rs_used = 0.0
    def miss(issue, lat):
        if lat > LAT[1]:
            while outst and outst[0] <= issue: heapq.heappop(outst)
            if len(outst) >= lfb: issue = max(issue, heapq.heappop(outst))
            heapq.heappush(outst, issue + lat)
        return issue + lat
    for i, (lane, kind, x, a, b) in enumerate(prog):
        sp = lane >= LANES - spill_lanes
        if kind == 2: U, Ud = U_idle, 0.0
        elif kind == 0: U, Ud = U_chase + U_rej * a, dep_chase + dep_rej * a
        else: U, Ud = U_copy, dep_copy
        if sp: U += spill_uops
        while used + U > rob:
            c, u = rq.popleft(); ret = max(ret + u / width, c); used -= u; disp = max(disp, ret)
        disp += U / width
        while rsq and rsq[0][0] <= disp: rs_used -= heapq.heappop(rsq)[1]
        while rs_used + U > rs and rsq:
            t, amt = heapq.heappop(rsq); rs_used -= amt; disp = max(disp, t)
            while rsq and rsq[0][0] <= disp: rs_used -= heapq.heappop(rsq)[1]
        issue = max(disp, lane_ready[lane])
        if kind == 2: comp = issue + LAT[1]; res = None
        elif kind == 0: comp = miss(issue, LAT[int(lev[i])]); res = comp if a else None
        else:
            t1 = miss(issue, LAT[int(xl.get(i, 1))])
            t2 = miss(t1 + redirect, LAT[int(src.get(i, 2))]) + 22
            comp = miss(t2, LAT[int(lev[i])]); res = t2
        heapq.heappush(rsq, (issue, U - Ud)); heapq.heappush(rsq, (comp if kind != 1 else res, Ud)); rs_used += U
        lane_ready[lane] = comp + 2 + (spill_lat if sp else 0); rq.append((comp, U)); used += U
        if flush and res is not None: disp = max(disp, res + flush * (a if kind == 0 else 1))
    while rq:
        c, u = rq.popleft(); ret = max(ret + u / width, c)
    return ret

if __name__ == "__main__":
    b = ("x1", int(sys.argv[1]))
    d = prep(b); m = d["m"]
    p0 = program(d, False); p1 = program(d, True)
    lev0 = levels(p0, False)[0]; lev1, src1, xl1 = levels(p1, True)
    out = {"block": f"x1-b{b[1]}", "m": m}
    for L3 in (104, 64):
        LAT = {1: 5, 2: 19, 3: L3}
        r = {"ship": run3(p0, lev0, {}, {}, 5.2, 5.2, 0, 0, 0, LAT) / m,
             "ck_W5_21": run3(p1, lev1, src1, xl1, 21, 7, 90, 25, 20, LAT) / m,
             "ck_W4_21": run3(p1, lev1, src1, xl1, 21, 7, 90, 25, 0, LAT) / m}
        for U in (18, 21, 23):
            r[f"R5_{U}"] = run5(p1, lev1, src1, xl1, U, 7, 90, 25, 20, LAT) / m
        r["R5_21_noredir"] = run5(p1, lev1, src1, xl1, 21, 7, 90, 25, 20, LAT, redirect=0) / m
        r["R5_21_idle21"] = run5(p1, lev1, src1, xl1, 21, 21, 90, 25, 20, LAT) / m
        out[f"L3_{L3}"] = {k: round(v, 4) for k, v in r.items()}
    print(json.dumps(out), flush=True)
```

Aggregation used for the table in section 3:
```python
import json
rows = [json.loads(l) for l in open("model3-x1.jsonl")]
for L3 in ("L3_104", "L3_64"):
    tot = {k: sum(r[L3][k] * r["m"] for r in rows) for k in rows[0][L3]}
    print(L3, {k: round(tot[k] / tot["ship"], 3) for k in tot})
```
</details>

<details><summary>Appendix D: price_review.py (section 5)</summary>

```python
"""C1 review: own est, lb and bookkeeping (x1 CPU ms). Inputs: the given census, the atlas, my census
(V0 realization) and my window-model runs (model3-x1.jsonl ratios). Prints the item table."""
base = 42.644 + 127.829                    # chase + spell+check (floors 61.28 inside)
bar = 10.58; budget = base - bar
M = 26_567_581; VC = 19_766_280; VK = 6_801_301; K = 417_288; BYTES = 44_441_545
SAVED = VK - K                             # 6,384,013 link reads
HOP_CORR = 1.10; MISS = 3.65; CHASE_CORR = 29.2
V0 = 0.96                                  # V0 realizes 0.96 of V1 (= given) saved reads and copied visits
# window-model ratios to shipped, 8 x1 blocks, m-weighted, L3 = 64 (corrected 29.2 ms basis)
W5_ck, R5_noredir, R5 = 1.660, 1.743, 1.802
SL_U = (1.802 - 1.674) / 3                 # ratio per extra uop per chased lane-step (R5 18 -> 21)
items = []
def add(name, ms, cls, count=None, ns=None, bk=True):
    items.append(dict(what=name, ms_x1=round(ms, 2), cls=cls, count_x1=count, ns_each=ns, bk=bk))
# savings (negative)
add("S1 hops skipped: checker window-model credit 1.115 ns a saved read (-7.12) x 0.96 V0 realization", -7.12 * V0, "UNKNOWN", round(SAVED * V0), -1.115, bk=False)
add("S2 tape code writes skipped, less token writes (checker)", -0.22, "PRICED", VK, -0.032, bk=False)
add("S3 spelling skipped on earlier-source copies (checker -5.29: 4.81M x 0.52 + 224k LONG x 12.41) x 0.96 V0", -5.29 * V0, "PRICED", round(5.03e6 * V0), -1.052, bk=False)
add("X1 memcpy of byte copies (checker: 307k x 8.53 ns + 32.1M B x 0.017)", 2.62, "PRICED", 307_000, 8.53, bk=False)
# chase loop (window model, census-scaled like the checker)
# V0 chases 4% of the copied visits that V1 copies: 0.04 x 6.80M more chased steps at the checker's 0.745 ns
b1 = 14.73 + (R5_noredir - W5_ck) * CHASE_CORR * 0.951 + 0.04 * VK * (14.73 / VC)
add("B1 chased-step window and dispatch: checker 14.73 + RS 97 and 4 spilled lanes (+2.30) + V0's extra chased steps (+0.20)", b1, "UNKNOWN", VC, None)
add("B1b lane-active test on every lane-step so idle spins skip the bookkeeping (+1 uop: 21 -> 22)", SL_U * CHASE_CORR * 0.951, "UNKNOWN", 27_060_000, None)
b7 = 5.42 + (R5 - R5_noredir) * CHASE_CORR * 1.004
add("B7 late-resolving flushes (checker 5.42) + front-end redirect before the copy path's source-log load (+1.73)", b7, "UNKNOWN", 1_147_000, None)
add("B8a copy-event latency (checker)", 0.77, "UNKNOWN", K, 1.85)
add("B8b copy and rejected-candidate uops (checker)", 2.18, "UNKNOWN", K, 5.22)
add("B6 remaining hops dearer from P, log and source-log lines (checker window model)", 1.36, "UNKNOWN", M, 0.051)
add("B2 P-gated cross-line neighbour probes (my V0 census, 1.99% of m at twin 0.3795)", 612_070 * 1.24e-6, "PRICED", 612_070, 1.24)
add("B3 rank-log 10T footprint: wiring's measured 10t_direct write-stream penalty 0.086 ns/B x 79.07 MB (6.8) + externality 2.2; range 3.4-19.8", 9.0, "UNKNOWN", VC, 0.455)
add("B4 dirty links lines written back L2->L3 after in-place marks", 1.2, "UNKNOWN", 12_000_000, 0.1)
add("B5 twin bitset P fused into wire (0.075 ns a rank) + patch after RLE1 edits (0.1)", 2.1, "PRICED", M, 0.079)
add("B9 variable-fill lane-quanta (253k with a copy x 3.5 ns)", 0.9, "UNKNOWN", 253_000, 3.5)
add("B10 fallback batch check of mark codes", 0.13, "PRICED", VC, 0.006)
add("M2 first touch of the pooled log: 10 threads x ~0.65 MB / 4 KiB x 0.81 us", 1.3, "PRICED", 1_600, 810)
# emit
add("B11 emit byte-offset checkpoint every 32 slots", 0.40, "PRICED", 830_237, 0.482)
add("B12 copy-token branch-out mispredict in the speller", K * MISS * 1e-6, "PRICED", K, MISS)
add("B12b token dispatch structure (new per-code test, shared-LONG discrimination or per-page token list restart); range 0.4-1.9", 0.8, "UNKNOWN", K, 1.92)
add("B13 source byte offset incl. tokens inside the 32-slot re-sum window (307k x 9.1 ns)", 2.8, "PRICED", 307_000, 9.12)
add("B14 later-source tokens spelled from the source tape (checker: 110.6k x 15 ns)", 1.66, "PRICED", 110_581, 15.0)
delta = sum(i["ms_x1"] for i in items)
bk = sum(i["ms_x1"] for i in items if i["bk"])
est = base + delta
# lower bound: most favourable credible price for every term, only unavoidable costs
lb_terms = {"S1 at corrected 1.10, no discount, given census": -SAVED * HOP_CORR * 1e-6,
            "S2 at 0.1 ns a 2 B code, net of token writes": -VK * 0.100e-6 + K * 3 * 0.067e-6,
            "S3 atlas per-word on all copied visits (E4 for later-source)": -8.08,
            "1 mispredict a copy (branch-free j>=2 pre-filter)": K * MISS * 1e-6,
            "1 token mispredict in emit": K * MISS * 1e-6,
            "memcpy bytes 44.4M x 0.017": BYTES * 0.017e-6,
            "P compare fused into wire, 0.02 ns a rank": M * 0.02e-6,
            "E4 per-segment CRC combines, 96 x 233 x 20 ns": 96 * 233 * 20e-6}
lb = base + sum(lb_terms.values())
lb_stale = lb - SAVED * (1.605 - HOP_CORR) * 1e-6
lb_pmu = lb + 8.08 - VK * 0.557e-6
if __name__ == "__main__":
    for i in items:
        print("%8.2f  %-8s %s" % (i["ms_x1"], i["cls"], i["what"]))
    print("delta %.2f  est %.2f  budget %.2f  bookkeeping %.2f" % (delta, est, budget, bk))
    g = -(items[0]["ms_x1"] + items[1]["ms_x1"] + items[2]["ms_x1"])
    print("gross saving %.2f ; minus X1 %.2f ; allowance for bookkeeping %.2f" % (g, g - 2.62, g - 2.62 - bar))
    emit = sum(i["ms_x1"] for i in items if i["what"].startswith(("S3", "X1", "B11", "B12", "B13", "B14")))
    print("emit-side net %.2f (pricer +0.40, checker +3.40)" % emit)
    for k, v in lb_terms.items():
        print("   lb %7.2f  %s" % (v, k))
    print("lb %.2f ; with stale hop %.2f ; with PMU spelling %.2f" % (lb, lb_stale, lb_pmu))
    print("chase-side max saving at corrected hop with free bookkeeping: %.2f" % (SAVED * HOP_CORR * 1e-6 + VK * 0.1e-6 - K * 3 * 0.067e-6))
```
</details>
