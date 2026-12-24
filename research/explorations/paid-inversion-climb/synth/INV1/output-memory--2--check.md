# Check: `om-late-buffer` (OM2, cell output-memory, candidate 2)

Independent adversarial checker of `synth/INV1/output-memory.md` section 2.2 (OM2 LateBuffer alone: the page-tape
Buffer bound at the chase on the shipped job order). Build-free: Python 3 + numpy; nothing compiled, no capture or
corpus rebuilt. Pins: decoder `10ffe9de12b6` (`/home/user/scratch/pic/base/src`), per-block inputs
`research/cost-map/results/block-costs.tsv` and `stage-times-vm.tsv`, the inventor's `om_pool.py`, `om_cache.py`
and climb b's `l3evict_sim.py` (imported unchanged, nothing of theirs rewritten). Script:
`synth/C/scripts/omlb_check.py`; outputs `synth/C/scripts/out/omlb_check.json` and `.txt`. Every traffic number
below is a model output (UNKNOWN as a time); no body has a wall time.

**Verdict: marginal (sub-bar; exact only with a corrected reset rule; kept for composition, not refined).**

| | inventor | checker |
|---|---:|---:|
| removed share of induced R+W (x1 shape) | 0.060-0.064 (0.074 SRRIP) | 0.042-0.051 (independent models); the inventor's 0.060-0.064 reproduce exactly in its own model |
| ceiling, ms x1 | 1.66 (1.90 SRRIP) | **1.54** |
| realistic, ms x1 | 1.09 | **0.44** (0.49 by the CPI route) |
| low, ms x1 | 0.69 | 0.02 |
| charged costs floor / real / high, ms x1 | 0.014 / 0.035 / 0.093 | 0.026 / 0.069 / 0.189 |
| exactness | PROVED ("the Program is reset at binding") | CHECKED: exact iff **both** per-use resets (`program.len` and `settled_crc`) move to every binding site; the stated premise alone has counterexamples, one of them a wrong-output hole on crafted input (section 3) |
| novelty | new-representation | **recombination** (moves an existing step, the LIFO pop of `contiguous.rs:333`, later in the same job) |
| bar 10.58 | below | below by 6.9x at the ceiling; below 4.1 under every favourable combination (section 6) |

## 1. Reproduction with the inventor's code (section A)

`P.simulate(..., "shipped")` and `P.late_bind`: Buffers **28 -> 25**, makespan 139.241 ms (model), own-worker Open
finishes 548 of 932, pending mean 6.41: as recorded. `om_cache.run` on the same jobs reproduces the committed
`out/om_cache-arms-QLRU.json` and the QLRU-A 1.25 row to the last digit:

| arm | policy | kappa | induced R / W KB a block | tape R / W | scratch R / W |
|---|---|---:|---:|---:|---:|
| shipped | QLRU | 1.20 | 1,258.3 / 1,266.8 | 282.8 / 273.3 | 975.5 / 993.5 |
| shipped-late | QLRU | 1.20 | 1,177.0 / 1,188.5 | 226.0 / 219.8 | 951.0 / 968.7 |
| shipped | QLRU-A | 1.25 | 1,283.2 / 1,281.4 | 291.4 / 271.0 | 991.8 / 1,010.4 |
| shipped-late | QLRU-A | 1.25 | 1,197.4 / 1,202.5 | 232.1 / 218.9 | 965.3 / 983.6 |

om_price's interpolation recomputed from the committed arms files: removed 0.0604 (LRU, kappa_cal 1.1906), 0.0617
(QLRU 1.216), 0.0643 (QLRU-A 1.2494), 0.0738 (SRRIP 1.4754, footprint outside 1.4 MB); ceiling (footprint-consistent)
**1.66**, SRRIP 1.90, realistic **1.09**, low **0.69**. The inventor's numbers are reproduced exactly; they are its
model's numbers, not PRICED savings (sections 2 and 5 show what they omit).

LateBuffer on #3940's head (not computed by the inventor; run records out of the scratch, QLRU at kappa 1.216 x
961.0/1101.1 = 1.0613): shipped 1,054.9 / 1,064.7, late 973.6 / 985.1 KB a block, **removed 0.0759** of a pool
scaled by 2,119.6 / 2,572.8 = 0.824. On #3940 the saving is the same size as on master (section 6).

## 2. Independent replay and models (sections B, C, D)

**Pool replay (own code from `contiguous.rs:309-365`).** Identical job schedule to the inventor's (all 3,448 jobs,
times to 1e-6 us). Buffers 28 -> 25 with either tie rule (completing worker first, or woken waiters first), and
28 -> 24 with the corrected chase (29.2 ms). One owner from pop to push: 0 overlapping [bind, finish end]
intervals in both arms. The chase starts at 0.809 of a Plan on average (p10 0.752, p90 0.841; 0.861 with the
corrected chase), so the inventor's 0.8 is fair.

**The novelty fact is only half true.** The dead interval of a recycled Buffer (end of the Finish that freed it ->
the first tape write of its next block) falls from a mean of 1,760.9 us (median 1,007.0) to 1,285.1 us (median
230.4). The median shrinks by 0.83 P, the mean by only **0.51 P**: the LIFO bottom keeps old Buffers. More
important, a line's own dead interval also contains the part of the previous Finish after that line was read
(the Finish reads its tape over all 549 us), so a late-bound Buffer is not "still L3-resident" for most of its
lines (next paragraph).

**Own stream, own cache.** A fully associative LRU of 20 MiB at the inventor's 1/8 scale (40,960 lines of 512 B)
and an own stream that differs from the inventor's in three ways, each taken from the source:
1. Scratch components are placed in the stage that first writes them, with the main re-reads (symbols by MTF, run
   records by Pass 1, ranks and bands by wiring, links by the chase), using each block's own VM stage shape.
2. **The dictionary is held by swap, not bound at the chase.** `Program::capture` swaps the decoder's
   `inline16`/`lens`/`spelling` into the Program (`program.rs:84-88`, "Reuse the previous job's vector allocations
   in this decoder"). The decoder writes its next block's dictionary at that block's seal, into the vectors it
   received at its previous capture. LateBuffer changes which vectors the decoder receives, not when they are
   written. The inventor's stream writes the whole B footprint (tape plus dictionary, 97.1 of 350.6 KB a block,
   27.7%) into the bound Buffer at the chase, so it credits the dictionary with the late-binding gain.
3. Tape (512 B a used page, 253.5 KB a block) written over the chase, read over the Finish; dictionary read in the
   first 30% of the Finish (hot slot reads).

Each arm is calibrated as the inventor does (the shipped arm reads the measured 1,282.2 KB a block):

| model | kappa_cal | shipped R / W | late R / W | removed (R+W) |
|---|---:|---:|---:|---:|
| inventor stream, own FA-LRU | 1.109 | 1,282.2 / 1,297.9 | 1,223.5 / 1,238.9 | **0.0456** |
| own stream, own FA-LRU | 1.1609 | 1,282.2 / 1,285.8 | 1,216.2 / 1,220.5 | **0.0511** |
| own stream, the inventor's QLRU-A class (points 1.15, 1.2) | 1.1566 | 1,282.2 / 1,184.8 | 1,226.9 / 1,136.2 | **0.0421** |
| own stream FA-LRU on #3940 (run records dropped; pool x 0.780) | 1.1609 | 997.6 / 1,004.6 | 932.1 / 938.7 | 0.0656 |

Fills by job (own stream, FA-LRU, at kappa_cal; KB a block):

| | shipped | late |
|---|---:|---:|
| tape, at the chase (RFO) | 210.6 (83% of 253.5) | 170.5 (**67%**) |
| tape, at the Finish | 25.4 | 24.8 |
| dictionary, Plan / Finish | 91.1 / 7.6 | 91.4 / 7.4 (unchanged) |
| scratch, Plan | 947.9 | 923.6 |

So two thirds of a late-bound chase's tape lines still come from DRAM. At the model's 21-25 MB/ms of line
touches, a line survives about 1 ms in a 20 MiB LRU after its last touch, and the previous Finish read most of
the tape well before it freed the Buffer. Of the removed traffic, 62% is tape RFO fills and their write-backs
(40.7 + 39.5 KB a block). The other 38% (24.3 + 24.5) is scratch that survives because fewer tape lines are
inserted, an indirect, near-cliff effect. The dictionary's share is 0.

**Cross-core snoops (section D).** Per-core 256 KiB LRU L2s, inclusive L3 with back-invalidation: a late-bound
chase finds 2,169 scaled tape lines (x4) still in the freeing core's L2, against 19 shipped, i.e. 4,300 extra real
lines x1. At 0 / 1 / 4 ns an RFO snoop that the store buffer mostly hides, that is 0 / 0.004 / 0.017 ms x1. The
count depends on write order against read order (the model writes and reads in one index order); even ten times
as many would cost under 0.2 ms.

## 3. Exactness (section F)

LateBuffer changes no value: Output and the tape bytes depend only on the block and its destination. `T.possible`
does not apply (no new value artefact). What keeps the result exact is the **per-use state of a recycled
Buffer**, which the shipped Plan resets at its start, before any path (`contiguous.rs:139-143`: `prog.reset()`
and `buf.settled_crc = None`). With late binding there is no Buffer at Plan start, so both lines must move.
`Buffer::finish` dispatches on that state in a fixed order (`contiguous.rs:219-242`): `settled_crc` first, then
`program.len != 0`, then the literal or runs path.

Exhaustive check: every sequence of length <= 4 of eight plan paths on one recycled Buffer (Program captured;
Program-route refused before or after the capture binding, then FinishedCrc or Inverted/NotHandled; small blocks
under 65,536, FinishedCrc or Inverted; MTF path), 18,056 finishes per placement:

| reset placement | wrong dispatches | shortest counterexample |
|---|---:|---|
| shipped (both at Plan start) | 0 | |
| **late, both resets at every binding site** | **0** | |
| late, `prog.reset()` at the capture binding only ("moved there") | 957 | [PROG_OK, PROG_REF_INV_pre]: dispatched to the stale Program |
| late, `settled_crc` reset dropped | 4,785 | [PROG_REF_FIN_pre, PROG_OK]: dispatched to the stale settled path |
| late, as literally specified (prog reset at capture, nothing else) | 5,367 | [PROG_OK, PROG_REF_INV_pre] |

What the two failures do:
- **Stale Program** (a Program-route block refused before the capture, or a small or MTF-path block, binds at its
  decline start without the reset). `Program::finish` gets the old `len` (`program.rs:131`), so it returns None,
  or emits the old segments and fails the CRC. The worker returns None and the call is redone by the production
  decoder. The bytes are correct, but the whole call is lost.
- **Stale `settled_crc`** (a FinishedCrc block, then a Program-route block on the same Buffer). The settled path
  copies `pre` and returns the previous block's verified CRC without computing one (`contiguous.rs:220-225`).
  `pre` still has the first block's length L_A when L_A >= the tape's `bytes` (`program.rs:117-121` only grows
  it). So a crafted stream whose second block decodes to length L_A and stores crc(A) passes the check at
  `contiguous.rs:359`, and the combined check in `valid()` folds stored CRCs (`:407`). The call returns wrong
  bytes. That is a malformed-input correctness hole.

The inventor's PROVED line ("the Program is reset at binding") is necessary but not sufficient. With the
corrected rule (both resets, at every binding site including decline paths and new Buffers from
`unwrap_or_default`), exactness holds: Buffers are interchangeable, because the page origin is relative to
`pre.len()` for both the writer (`program.rs:121`, `out_tail_tour.rs:44`) and the reader (`program.rs:152`),
and `find_runs` clears `runs` (`rle.rs:494`). The shipped pool already recycles arbitrary Buffers, so the
primary row, the LIFO cut, periodic or multi-cycle refusals (`chase_pages` refuses inside the capture, after the
late binding: the `_post` paths) and RLE1 (the settled path) add nothing beyond this table.

## 4. STOPs and prior records

No STOP is repeated.
- **L151 pooled-buffer-affinity-i9** (STOP, binding DRAM: "LIFO recency, a likely L3-resident buffer, beats
  writer identity"; +0.607/+0.734 GB DRAM, 1.016/1.031). This is the same lever, which free Buffer a Plan gets.
  LateBuffer moves in the direction L151's binding favours (more recency), so it does not repeat it. L151's
  measured penalty for lost recency is of the same order per B/B as the capacity price used below.
- L278 (separate page tape 1.014: MOVE + COVER), L153 (staggered phases, +0.421 GB), L263 (own-worker finish,
  NOISE) and L259 (whole-block reordering <= 0.7%) are different mechanisms. LateBuffer moves no work, adds no
  copy and changes neither the finisher nor the order.
- **The capacity model failed its one out-of-sample cell** (climb b E1 check,
  `synth/C/b-seed-sys-output-l3-evict--1--check.md` s4.3). At 8 threads the measured induced read rises by a third
  (1,698 against 1,282 KB a block); the model predicts a two-thirds fall. Every removed share here, the inventor's
  and mine, inherits that: UNKNOWN.

## 5. What the inventor missed or mischarged

| item | inventor | checker | effect |
|---|---|---|---|
| credit base | the whole 25.96 ms route excess | the excess includes 6.22 ms x1 of extra retired instructions (E1 check s4.1), which a residency change cannot remove: CPI-type 19.13 ms (12.10 without wiring) | ceiling down by 26% |
| dictionary | bound with the tape at the chase (27.7% of B) | held by swap (`program.rs:84-88`); the model shows its fills unchanged | removed share 0.060-0.064 -> 0.042-0.051 (with the cache-model change) |
| cache organisation | 16-way set-associative, one policy calibrated each | fully associative LRU gives 0.0456 on the inventor's own stream | the share is model-structure sensitive (0.042-0.074 across the five models) |
| bookkeeping | one lock round trip on 932 Plans x4 (233 x1) | every Plan binds once: 431 x1 (the 198 runt Plans bind at their decline start); 60 / 150 / 400 ns | 0.026 / 0.065 / 0.172 ms x1 |
| cross-core RFO snoops | not charged | 4,300 extra real lines x1 (model) | 0 / 0.004 / 0.017 ms x1 |
| tape RFO price | the average induced line | the chase writes the tape in whole 64 B quanta (`copy_nonoverlapping` of 64 B, `out_tail_tour.rs:59-66`), 12 lanes, about 1.1 ns a code, so about 35 ns of chase work a line. At two to four stores a line, a 56-entry store buffer covers 14-28 lines (0.5-1 us) of pending RFOs, so the DRAM latency of a tape RFO is mostly hidden; its cost is fill-buffer and bandwidth pressure (argued, not measured) | the direct (tape) part, 62% of the removal, is worth less than average: the realistic case is a high estimate |
| reset rule | `prog.reset()` only | both resets at every binding (section 3) | no cost; a correctness condition |
| first touch | not counted | 3 fewer Buffers (28 -> 25), about 1 MB of first touch: +0.07 ms x1. The DRAM-rate relief on the fault price is 0.8-1.9 ms x1 at 65-158 cycles a fault per GB/s, but the measured whole-call capacity price already contains it, so it is not added | upside, not credited |

## 6. Prices (section E; ms x1; PRICED from measured prices x model counts, so the removals are UNKNOWN)

| model (removed, B/B removed) | inventor's price (25.96 x share) | CPI pool (19.13 x share) | capacity price 1.8 / 4.05 / 9.0 ms per B/B, less high / real / floor cost |
|---|---:|---:|---:|
| inventor, best footprint-consistent QLRU-A (0.0643, 0.174) | 1.64 | 1.20 | 0.12 / 0.64 / **1.54** |
| inventor, SRRIP (0.0738, 0.200) | 1.89 | 1.39 | 0.17 / 0.74 / 1.77 |
| inventor stream, own FA-LRU (0.0456, 0.124) | 1.16 | 0.85 | 0.03 / 0.43 / 1.09 |
| own stream, FA-LRU (0.0511, 0.138) | 1.30 | 0.95 | 0.06 / **0.49** / 1.22 |
| own stream, QLRU-A class (0.0421, 0.114) | 1.07 | 0.78 | 0.02 / **0.39** / 1.00 |
| #3940 head, inventor QLRU (0.0759 of 0.824) | 1.60 | 1.17 | 0.12 / 0.62 / 1.50 |
| #3940 head, own FA-LRU (0.0656 of 0.780) | 1.30 | 0.95 | 0.06 / 0.49 / 1.22 |
| held-out shape, inventor QLRU (0.0461 of a model-scaled 2.157; UNKNOWN) | 2.56 | 1.88 | 0.30 / 1.02 / 2.40 |

The capacity price is the in-situ measurement of added capacity traffic (1.8-9.0 ms x1 per B/B, geometric mean
4.05; E1 check s4.4).
- **Ceiling 1.54**: the best footprint-consistent removal (0.174 B/B) at the top of the measured price (9.0),
  less the cost floor (0.026). The CPI-pool route gives 1.20. The inventor's 1.66 credits the instruction share.
- **Realistic 0.44**: the mean of the two own-stream models (0.49 and 0.39) at the geometric mean price, less
  0.069. The CPI-without-wiring route gives 0.49.
- **Low 0.02.**
- **Shipped stages replaced:** none. The saving accrues in the CPI excess of the chase (tape RFOs) and,
  indirectly, of mtf, pass1, induction and wiring (scratch). It would be about 0.17 ms wall (0.385 a ms x1).
- **DRAM:** 4.121 -> 3.98-4.01 B/B (own models; the inventor's 3.947-3.957). E2's floor moves from 102.0 to about
  98-99 ms wall, far from 83.9.

**Every favourable combination stays far below the bar.** Take SRRIP's share at the full pool (1.89), add the
whole first-touch relief (up to 2.2 at 0.200 B/B), and the total is still under 4.1 ms x1. The model-scaled
held-out shape gives at most 2.6 ms x1.

## 7. Novelty and duplicates

- **Recombination: true.** The page tape and Program keep their representation. What moves is the LIFO free-list
  pop (`contiguous.rs:333`), from `take()` to a later point of the same job. That is a reordering of an existing
  step, not a new typed operation. `LateBuffer` in `synth/types.md` is a binding time, value-identical by its own
  definition. The novelty fact ("shortens the dead interval by 0.8 P") holds for the median (0.83 P) but not the
  mean (0.51 P), and two thirds of the tape still misses (section 2).
- **duplicate_of: none in the pool** (c1-c17 are front, induction, wiring, format, cross-block and spelling
  bodies). It is item 4 of the same inventor's OM1 (`om-role-affine-pool`), which carries it.
- Respecting live holds: it draws on none of Pass 1, the run records or `ret_start`. It is priced on #3940's head
  anyway (section 1, section 6). One composition risk is UNKNOWN: if #3936's buffer overlays move the page tape out
  of the pooled Buffer, OM2 has nothing left to bind.

## 8. Plausibility, uncertainty, next step

- **Plausibility 0.005**: the probability that a body of this shape saves >= 10.58 ms x1 on x1 AND held-out.
  The most favourable combination falls short by 2.6x on x1. The held-out shape is not a capture and also
  falls short.
- **Uncertainty 0.25**: the removed share is model-structure sensitive (0.042-0.074) and the attribution is
  UNKNOWN, but no reading reaches the bar.
- **Refine hint:** do not refine OM2 alone. Carry it only inside OM1's i9 arm (or as a free switch of #3936's
  `bench-output-residency-i9` recipe), with **both resets at every binding site**. Re-run OM1's model with the
  dictionary held by swap: OM1's "all together" 0.49 also contains the dictionary credit this check removes.
- **Next action** (cheapest raise-or-kill): one extra arm in an already-registered i9 run. Kill it if IMC bytes
  per output byte fall by less than 0.05 B/B (model 0.11-0.17) or if the chase stage's cycles do not fall.

## 9. Witness

```
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/omlb_check.py A    # inventor code reproduced, #3940 (233 s)
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/omlb_check.py B F  # replay, binding, dead interval; exactness (< 1 s)
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/omlb_check.py C    # own stream + FA-LRU, inventor stream + FA-LRU, own stream + QLRU-A (1.15/1.2), #3940 (305 s)
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/omlb_check.py D    # per-core L2 snoops, fills by job (37 s)
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/omlb_check.py E    # prices (< 1 s)
```
(`Q` re-runs only the QLRU-A calibration. A first C run probed QLRU-A at 1.35/1.45 and extrapolated to 1.16,
giving 0.0425. The bracketing points give 0.0421, and the recorded C section comes from a fresh full C run that
uses them; its FA-LRU numbers are identical to the first run's.)

Inputs: `block-costs.tsv`, `stage-times-vm.tsv`, the committed `out/om_cache-arms-{LRU,QLRU,QLRU-A,SRRIP}.json`, and
the in-situ induced read of 1,282.2 KB a block. Prices: the route excess 25.96 and its CPI part 19.13 / 12.10, and
the capacity price 1.8 / 4.05 / 9.0 ms x1 per B/B (E1 check s4.1, s4.4). Key outputs are in
`out/omlb_check.json`:
- A: 28 -> 25 Buffers; removed 0.0604 / 0.0617 / 0.0643 / 0.0738; 1.66 / 1.90 / 1.09 / 0.69 reproduced; #3940
  0.0759.
- B: identical schedule; dead interval mean 1,761 -> 1,285 us, median 1,007 -> 230 us.
- C: 0.0456 / 0.0511 / 0.0421.
- D: tape RFO fills 210.6 -> 170.5 KB a block; 4,300 extra snooped lines x1.
- E: ceiling 1.54, realistic 0.44.
- F: 0 / 0 / 957 / 4,785 / 5,367 wrong dispatches.
