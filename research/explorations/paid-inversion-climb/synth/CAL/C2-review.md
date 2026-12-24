# C2 review: adversarial cost review of Syms->Strips+ThinQ (the front writes Pass 1's outputs directly)

Status: COMPLETE. This reviews [C2-price.md](C2-price.md) (worker) and [C2-check.md](C2-check.md)
(checker). It is build-free and blind. Inputs were:
- Python 3 with numpy on the 16 captures;
- the shipped source at /home/user/scratch/pic/base/src;
- disassembly of the pinned binary /home/user/scratch/pic/arms/ref-10ffe9de/pic_call-default (objdump);
- llvm-mca models of its loops;
- captures/callgrind.md and calib/callgrind-rows.json;
- vocab/prices.md;
- research/cost-map/results (i9-stage-counters.json, 10t_direct, all roles, x4 divided by 4).

Nothing was compiled. The disclosure is in section 9.

**Result. lb 25.49 ms, est 46.46 ms (range 39.0 to 58.7), state bookkeeping 0.92 ms (0.77 to 1.28). Verdict: promising.**

The root budget is 56.49 ms x1: shipped mtf 32.537 plus pass1 34.534 is 67.071, less the 10.58 bar. The
three prices compare as follows.

| pricer | est | lb | bookkeeping |
|---|---|---|---|
| worker | 45.44 | 23.65 | 0.64 |
| checker | 46.07 | 25.05 | 0.91 |
| reviewer (this file) | 46.46 | 25.49 | 0.92 |

The three agree to within 1.0 ms. The central saving is 20.6 ms, 1.95 times the bar. The estimate is
1.27 ms above the 0.8 x budget line (45.19), which the asynchronous climb superseded. Only the case where
every term is high (58.7) fails the bar.

## 1. What the body must replace (shipped source)

**Shipped route** (placed/contiguous.rs `plan`):
1. `front_compact` runs `front_avx2_u8`, but only when `pos256` is empty (every symbol is below 256) and
   AVX2/BMI are present. Otherwise it runs the scalar front. All capture symbols are at most 101 and
   every alphabet has at most 100 bytes, so the AVX2 front runs. The front produces:
   - u16 records (byte<<8 | len, cut at 127);
   - `cnt[256]`, and n.
2. If `n >= 65_536`, `try_program` runs:
   - `Self::cap(recs.len(), n, p)`;
   - `lazy_counts_admit(recs, n) || within_cap`;
   - `records_injective(recs)`.
3. `construct_capped` then does `out.resize(n + 16, 0)`, runs `construct_first_slot8`, checks
   `over || m > cap.m || ns > cap.strips`, sets the trace mark `OpenPass1End`, and calls `finish`.
4. On failure the fallback is `invert_and_unrle_runs(&s.runs, ...)`.

**Dead state on the success path, confirmed in source:**
- `finish_with` with QUEUE=true reads no records. The only `each_run(records, ...)` is in the `!QUEUE`
  branch, at open.rs:1343.
- `Runs.counts` and `Runs.trusted` are read only by non-Open routes: `fill_avx2_trusted` at runs.rs:1853
  and the `mtf_compact` route.

So the records and `cnt` are needed only for fallback.

**What depends on n.** The `out` length (and with it `in_out = out.len()/2048`), `p < n`, `Self::cap` and
the Open dispatch all depend on n, and n is known only after the front. The body must therefore:
- size `out` by the bound. `in_out(900016) = 439 = in_out(n)` for every x1 Open block, since the minimum
  Open n is 899,809, so the layout and zeroing do not change on x1;
- move admission after the pass;
- dispatch on the symbol count. Each non-EOB symbol adds at least one row, so `syms - 1 >= 65,536`
  implies `n >= 65,536`. All 233 Open blocks have at least 70,294 symbols; every other block has at
  most 844.

**The front's failure exits** (`span > 22`, `q > 21`, slack, `big > max_len`, `n > max_len`) all mean an
invalid block. In the fused body they fire after queue writes, so the block bound must hold during the
pass. It is part of the per-word flag and of the thick re-test, both charged.

## 2. Attacks

### 2.1 Hidden or free intermediates

No consumer on the success path still needs a record, `cnt` or `trusted` (section 1).

The intermediates the body still needs are all charged:
- the admission record count (B3);
- per-byte totals for `finish`'s `all` assertion (B4, from cursors plus `thick_rows`);
- `First.runs`, from the literal count;
- the bound-sized `out` (I7, which zeroes no more than shipped on reused buffers).

The trace mark `OpenPass1End` sits before `finish`. So `finish`, which does not read records, stays in
the downstream stages, unchanged and correctly uncharged here.

Not credited, though it may be inside the pass1 timer: `records_injective` (SSE2, about 1.1 ms),
`within_cap` (5 blocks) and `Self::cap`. The front's record stores (about 33 MB x1) and its first touch
of the record buffer would also vanish; also not credited.

### 2.2 Per-visit and per-run work where nothing is saved

All of this is charged on the whole set; none of it is credited a saving:
- every word (390,289): an event flag of 8 slots and an admission count of 2 slots;
- every literal in a slow word: 1.53% of literals, from my witness;
- every thick run: a re-test of 5 slots and a count of 5 slots;
- every thin run: the push, which is the same work as in shipped Pass 1 but now inside the front's
  latency-bound loop. llvm-mca puts it at +1.0 cycle per thin literal net of the removed emission;
- every literal: a register spill of 0 to 2 slots (inside I2).

### 2.3 Scatters, probes and working sets

The ThinQ push scatters to per-byte chunk lines: 150 to 300 active lines, about 830k new lines on x1.
That is unchanged from shipped Pass 1, and its stall sits in R.

No random access is added:
- `thin_of(c)`, `thick[c]`, `thick_rows[c]`, the cursors, WTAB and STEPS are all L1-resident;
- strips are appended sequentially;
- no rand_hop_* term applies.

What the attack does find is that the two passes' L1 working sets now coexist: STEPS, 4 KB of cursors,
3 KB of per-byte arrays, WTAB, 10 to 19 KB of active queue lines, and the syms and bitmap streams. That
is close to the 32 KB L1D. Charged as U3.

### 2.4 Data-dependent branches

**Thin/thick** moves from Pass 1 into the front. I charge k = 1.45 per thick run (range 1.15 to 1.85) at
3.65 ns (range 3.30 to 4.11, the front's and Pass 1's measured bad-speculation attribution of 16.2 and
20.2 cycles per mispredict). Two sources give k:
- the i9's all-role Pass 1 total of 1.358M mispredicts, less 1 per long run, per 256-record batch and per
  chunk, gives 1.42;
- callgrind's simulated rate is 1.36, 1.62 and 1.45 on b1, b51 and b379.

**Other branches:**
- The front's long-path branches (2 per long run) disappear; this is credited in E1.
- Slow words cost 2 mispredicts each (B1).
- Chunk-full costs 1 per chunk (I5).
- Interleaving the thin/thick outcomes into the global history the front's own branches use is charged
  as U2.

### 2.5 Memory-level parallelism

In Pass 1, the byte c comes from a sequential record stream, so queue-store addresses resolve far ahead.
In the fused loop, c is the output of the MTF vpshufb chain, which is the critical path. Each store
address resolves only when the chain reaches it, so fewer RFOs are in flight at a time.

Two things offset this partly:
- stores are spaced about 2.4x further apart per literal;
- the 56-entry store buffer, at about 0.25 stores per cycle, covers about 200 cycles. That hides
  L3-latency RFOs but not DRAM ones.

This is charged as R (50% of the shipped residual, range 15 to 100%) plus U3.

### 2.6 First touch, RLE1, CRC

None of these changes:
- the body writes no output byte;
- buffers are reused per thread;
- `rle_meta` is collected from the queues in wiring;
- the CRC is checked in spell+check.

T.FLOORS (first touch 41.34, CRC 10.09, stores 3.56) belong to output-writing bodies and stay
downstream.

### 2.7 Fallback and dispatch

There were 0 post hoc refusals among the 233 Open blocks:
- 198 outright, 30 lazy-dense, 5 within_cap;
- maximum m 231,600, maximum strips 5,264;
- symbol-count dispatch is exact on x1.

Off x1, a refused block wastes the fused pass (about 0.2 ms), then re-runs the front from the intact syms
(0.14 ms) and the shipped fallback. An early exit avoids that for blocks certain to be refused: when the
bitmap popcount of literals exceeds 0.21 x max_len, records are at least the literals and n is at most
max_len, so the block will be refused, and it can be routed away before the walk.

### 2.8 Stage-price staleness

The mtf and pass1 prices come from 0.5.33-era counters. The 0.5.35 callgrind (ref-10ffe9de) gives 27 to
28 front Ir per literal, against 28.3 in the counters, and 24 to 31 Pass 1 Ir per run, against 26.4. So
they are not stale. The saving depends one-for-one on Pass 1's true cost, because the body removes all of
it.

## 3. Reviewer's price (x1 ms, 10t_direct, 4.9145 GHz)

My counts are my own x1 fits from the captures:

| quantity | count |
|---|---|
| literals | 15,143,354 |
| thin | 14,388,333 |
| thick (= strips) | 755,021 |
| long (>127) | 181,546 |
| words | 390,289 |
| chunks | about 40,500 |
| slow-word literals | 1.53% |
| slow words | about 5,900 |

| id | item | class | central | low | high |
|---|---|---|---|---|---|
| E1 | kept front decode: measured mtf 32.537 less the 127-split path (89 instr at IPC 3 plus 2 mispredicts per long run) | PRICED | 30.12 | 29.73 | 30.60 |
| I2 | net thin change: push 9 to 10 slots plus 0 to 2 spill, less the 6-slot emission; llvm-mca +1.0 cycle (0.5 to 1.6) per thin literal | PRICED | 2.93 | 1.46 | 4.68 |
| I3 | inlined thick block, about 52 slots, about 21 cycles (15 to 29), less the emission of 573k thick literals at most 127 | PRICED | 3.02 | 2.09 | 4.25 |
| I4 | thin/thick mispredicts in the front: k 1.45 (1.15 to 1.85) x 3.65 ns (3.30 to 4.11) | PRICED | 4.00 | 2.87 | 5.74 |
| I5 | push_slow, chunk takes, epoch cuts: 40.5k x 100 cycles (80 to 150) | PRICED | 0.82 | 0.66 | 1.24 |
| I6 | per-block Pass 1 state init, all_thin, heads: 233 x 2,000 cycles | PRICED | 0.10 | 0.07 | 0.12 |
| I7 | out zeroing, 11,506,895 B x 0.045 ns/B (unchanged) | PRICED | 0.52 | 0.52 | 0.52 |
| B1 | per-word event flag (8 slots, all words), slow-word literal checks (8 slots), 2 mispredicts per slow word | PRICED | 0.35 | 0.31 | 0.49 |
| B2 | event re-test after every thick run, 5 slots | PRICED | 0.23 | 0.18 | 0.31 |
| B3 | admission record count: 2 slots per word plus 5 per thick run | PRICED | 0.28 | 0.23 | 0.39 |
| B4 | per block: post hoc Cap::cap, lazy_counts_admit, p<n, O(256) injectivity, per-byte totals, dispatch | PRICED | 0.06 | 0.05 | 0.10 |
| R | surviving shipped Pass 1 store and memory stall, 50% (15 to 100%) of 5.5 | UNKNOWN | 2.75 | 0.83 | 5.50 |
| U1 | front-end, DSB and JCC exposure of the larger loop | UNKNOWN | 0.50 | 0 | 1.80 |
| U2 | predictor interference between the thin/thick outcomes and the front's branches | UNKNOWN | 0.30 | 0 | 1.00 |
| U3 | L1 pressure, late store addresses and 4K aliasing | UNKNOWN | 0.50 | 0 | 2.00 |
| F | fallback: 0 refusals and 0 capture failures on x1 | PRICED | 0 | 0 | 0 |
| T | first touch, RLE1, CRC: unchanged | PRICED | 0 | 0 | 0 |
| X | exactness (section 6) | PROVED | 0 | 0 | 0 |
| | **total** | | **46.46** | **39.00** | **58.73** |
| | saving against 67.071 | | 20.61 | 28.07 | 8.34 |

The case where every term is high sits 2.24 ms over the budget. Combining the half-ranges in quadrature
gives about 4.5 ms, so the budget is about 2.2 of those above the central price.

**Cross-checks:**

| check | result |
|---|---|
| slot model at the front's measured rate (2.99 slots per cycle), with mispredicts, 50% R and 0.5 FE | 46.26 |
| slot model at Pass 1's rate (2.41 slots per cycle, stalls inside the rate) | 53.14 |
| top-down: retiring/4 29.48, bad spec 6.44 (18 cycles per mispredict), FE 1.64, BE 7.04 (front's own plus 50% of Pass 1's), zeroing 0.52 | 45.11 |

**llvm-mca on skylake**, cycles per iteration at dispatch 4 and 6:

| loop | dispatch 4 | dispatch 6 |
|---|---|---|
| shipped front fast loop | 8.51 | 8.61 |
| fused | 10.01 | 9.21 |
| fused, V carried | 10.01 | 9.10 |
| fused, with a spill | 10.01 | 9.01 |
| Pass 1 thin loop (measured 4.2) | 5.51 | 4.11 |

As a calibration, llvm-mca's 8.5 plus mispredicts (1.16) and the other paths gives about 10.7 cycles per
literal, against the front's measured 10.56. A 1 to 128 iteration ramp shows the fused iteration's latency
from an empty pipeline is 28 cycles, against 23 shipped. Because the push hangs off the chain and does not
feed the next iteration, this does not raise the throughput cost of a mispredict, so I4 keeps 3.65 ns.

## 4. Lower bound (PRICED; unavoidable slots at 4-wide, no mispredicts, no stall)

| term | ms |
|---|---|
| L1 kept front retiring slots (478.9M) less emission (6 x 14.96M) and split (89 x 181.5k) | 18.97 |
| L2 thin push, 7 slots x 14.39M | 5.12 |
| L3 thick block, 16 slots x 755k | 0.61 |
| L4 chunk takes, 30 slots x 40.5k | 0.06 |
| L5 out zeroing | 0.52 |
| L6 exactness floor: 6 slots per word plus 2 per thick run | 0.20 |
| **lb** | **25.49** |

## 5. State bookkeeping: the twin-copy calibration

In #4010, the twin-copy body passed a first pricer, but its exactness state cost 71.7 ms against an
allowance of 17.6. That state was rank logs, reverse scatter to visits and neighbour probes. For C2,
every piece of state that keeps the result exact is listed below with where it is produced, where it is
consumed, and the set it is charged on.

| state | produced | consumed | charged on | ms |
|---|---|---|---|---|
| queue cursors (Slot8 cur/end), chunk heads | thin push, push_slow | thin push, `thin_of`, `finish` | every thin run, thick run and chunk | in I2, I3, I5, as shipped |
| V iota, m, and pos = m + T | thin push, thick block | queue stores, strips, flags | every literal | in I2, I3 |
| thick, thick_rows, ns, strip edges | thick block | arena (downstream) | every thick run | in I3 |
| per-word event flag (p window, 2^16 epoch, block bound) | each word start | each literal's fast or slow path | all 390k words; all 232k slow-word literals | B1 0.35 |
| event re-test after a thick run (pos jumps by w) | thick block | the word's following thin runs | all 755k thick runs | B2 0.23 |
| admission record count, literals + sum(ceil(w/127) - 1) | per word, per thick run | post hoc Cap::cap, lazy_counts_admit | every word, every thick run | B3 0.28 |
| per-byte totals, caps, p<n, injectivity, dispatch | block end | `finish`, admission | every block | B4 0.06 |
| fallback detection (post hoc refusal, front re-run from intact syms) | block end | route | every block | 0 on x1; about 0.34 per refused block off x1 |

There is no rank log, no scatter to visits and no neighbour or partner probe. The body keeps both the set
and the order of Pass 1's takes; it only removes the materialised record stream between two passes that
already run in the same order.

The one subset saving is the long-run split path (2.42 ms, inside E1). It is credited only after the
thin/thick identification is charged on every literal (the compare in I2, the mispredicts in I4) and the
thick block on every thick run (I3).

Bookkeeping is 0.92 ms. The allowance (the budget less everything else) is about 10.95 ms, so it uses
about 8%. The twin-copy body used 4.1 times its allowance. No phantom winner is found here.

## 6. Exactness and per-unit ratio

**Exactness (PROVED informally, with two independent witnesses).** Four steps:
1. Injective `seq_to_unseq`, together with literal ranks of at least 1, means the front's (byte, width)
   stream is exactly the maximal runs of L.
2. `take_thick` merges 127-cuts first, so Pass 1 makes one take per maximal run. The fused body issues
   the same (c, pos, w) takes in the same order, so every Pass 1 output is equal.
3. Admission depends only on the record count, n, p, m, ns and over, so the post hoc check is equivalent.
4. A word holds at most 64 literals, so its thin runs advance at most 1,024 rows between re-tests. The
   window flag is therefore sound.

My witness (`witness.py`) reports ALL OK on 16 of 16 captures for each of:
- decode equals the maximal runs;
- the hoisting flag never admits a thin run that holds p, crosses 2^16, or passes max_len;
- the record count identity.

It also gives the slow shares: 594 of 39,231 words and 25,364 of 1,655,711 literals. The checker's
exact.py also reports ALL OK. `tools.possible(['Syms'], ['ThinQ','Strips'])` is True, and
`tools.budget` is 56.49.

The B5 re-proof of the moved unsafe stores, and the bound-sized-buffer and `in_out` obligations off x1,
remain owed before any production change. They are not costs on x1.

**Per-unit ratio against callgrind.md:**

| measure | b1 | b51 | b379 |
|---|---|---|---|
| shipped Ir per visit (front + construct_first_slot8) | 33.7 | 31.1 | 29.4 |
| modelled fused Ir per visit | 22.0 | 21.6 | 20.3 |
| Ir ratio | 0.65 | 0.70 | 0.69 |
| Bcm per visit ratio | 0.74 | 0.73 | 0.79 |

On the i9 at x1, shipped is 32.3 instructions and 12.40 cycles per visit. The fused central price is
8.59 cycles per visit, a ratio of 0.69.

Why the ratios come out this way:
- Removed per unit: record encode (4 instr per literal), Pass 1 record transport and loop control (6 of
  the 19 thin-loop instructions per run), `take_thick` call marshalling (about 32 per thick run), the
  127-merge (about 10 per continuation) and the split path (about 89 per long run).
- Added per unit: the push (about 10 per thin run), the inline thick block (about 52 per thick run,
  against about 97 for `take_thick` plus its call), and word bookkeeping (about 0.5 per literal).
- Cycles fall less than instructions because the mispredicts move rather than vanish, and part of the
  store stall survives.

## 7. Differences from the worker and the checker

- **Thin term.** I price it from llvm-mca's measured loop delta, not from slot counts at 0.30 cycles per
  slot. E1 + I2 = 33.05, against the checker's 33.49 and the worker's 33.68.
  The 0.30 rate (3.33 slots per cycle) is above the front's measured 2.99 retiring slots per cycle, so my
  high cases use 0.334.
- **New unknowns.** U2 (predictor interference, 0.3) and U3 (L1 pressure, late store addresses and 4K
  aliasing, 0.5) are new. Neither pricer itemised them.
- **Mispredict price range.** k and the price match the checker, but I widen the price range to the
  measured bad-speculation attribution (3.30 to 4.11 ns).
- **Slow words.** My witness gives 1.53% of literals in 1.51% of words; the checker gives 1.39% and
  6,262 words. The effect is +0.01 ms.

## 8. Search effort, charged CPU and wall time

These are three separate quantities:
- **Search effort.** The witnesses took about 2 s each; objdump and llvm-mca took seconds. Over the review,
  that is minutes of wall time. None of it is decoder CPU, and none of it is charged.
- **Charged decoder CPU.** These are the x1 ms above, for route 10t_direct at release 0.5.35, from
  0.5.33-era counters at 4.9145 GHz.
- **Whole-call wall time.** Not measured here; no number above is a wall time. Measuring it serially
  belongs to the lane, after CAL passes.

## 9. Blindness disclosure

I read no outcome record. That includes frontier/, docs/journal, docs/site, map/, LEDGER.md, rounds/,
W*/, other explorations, git log and PR text.

The only exposure came through the task text:
- the worker suggests comparing a research-only `mtf-fold` feature;
- the checker disclosed that a Cargo.toml comment says that feature's batch measure STOPped. No numbers
  were given.

I did not open Cargo.toml or search for `mtf-fold`. Every figure here follows from the itemised evidence.
The principal should weigh the exposure.

## 10. Verdict

**Promising.** Under the asynchronous rule, the body qualifies for the shortlist:
- its realistic saving of 20.6 ms clears the 10.58 bar by 1.95 times;
- three independent pricers reproduced the numbers within 1.0 ms;
- the semantics were checked by two witnesses and `tools.possible`.

The estimate is 1.27 ms above the superseded 0.8 x budget line. Only the case where every term is high
fails the bar.

The deciding unknowns are:
- the fused loop's issue rate (I2);
- how much of Pass 1's store stall survives (R, U3);
- k (I4);
- the cold block's size (I3).

**Next check** (only once CAL allows): a standalone lane replay of the fused literal loop on the 16
captures.
- Under callgrind, test the predicted Ir ratio of 0.65 to 0.70 and Bcm ratio of 0.73 to 0.79 per visit.
- Under perf, measure all-in cycles per literal: the central price predicts 14.6, the budget is reached at
  17.9, and the shipped front alone runs at 10.56.

Prune if the replay exceeds 17.9 cycles per literal all in, or if R survives above 100%.

## Replay

The scripts are in /tmp/claude-0/s/467982003294/scratchpad/c2rev/. That directory is not durable; the
commands and inputs are given here.

```
python3 -I /tmp/claude-0/s/467982003294/scratchpad/c2rev/witness.py   # exactness, hoisting, record count, slow shares: ALL OK
python3 -I /tmp/claude-0/s/467982003294/scratchpad/c2rev/final.py     # table of section 3, lb of section 4
python3 -I /tmp/claude-0/s/467982003294/scratchpad/c2rev/ratio.py     # per-visit ratios (needs counts.json from counts.py)
python3 -I /tmp/claude-0/s/467982003294/scratchpad/c2rev/admit.py     # 198/30/5 admission, 0 refusals, dispatch bounds
llvm-mca -mcpu=skylake -dispatch={4,6} -iterations=1000 {front_ship,front_fused,front_fused_vcarry,front_fused_spill,p1_ship}.s
```

The loop bodies were transcribed from the disassembly of `front_avx2_u8` (0x3d280 to 0x3d2f2),
`process_chunk_slot8_avx2<true,true>` (0x66350 to 0x6639d) and `take_thick` (0x664d0) in the pinned binary.
