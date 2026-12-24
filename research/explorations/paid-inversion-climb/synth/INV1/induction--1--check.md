# Check: IND-1-PES-W (cell-induction candidate 1)

Independent adversarial check of "PES-W: predicated elimination step over register tail windows"
(`synth/INV1/induction.md`, IND-1). Build-free: Python 3 and numpy on the shared captures, callgrind_annotate
on the existing calibration profiles. Shipped semantics pinned to 10ffe9de12b6
(`src/open/endpoint/out_scratch_flat.rs:2060-2187` `eliminate_narrow_bm8_avx2`, `:2683-2740` `put_cold_bm8`,
`:87-118` `put`; `endpoint.rs:79` `NARROW_NODES`). Evidence classes are kept apart: PROVED / CHECKED
(exhaustive or replay), PRICED (counts x vocab prices), UNKNOWN (models). Search effort is at the end.

**Verdict: STOP.** Replaces: eliminate only (the BM8 hot loop; the cold join path is unchanged).

| | inventor | check |
|---|---|---|
| counts (kinds, empties, joins, cold, back, collisions) | as listed | **reproduced exactly** (x1 and held-out) |
| exactness | "exact on 16/16" | **REFUTED for the stated TailWindow rule** (7/8 x1 and 7/8 held-out blocks wrong at every D; smallest counterexample L = (1,0,0), p = 0, LIMIT 1). A repaired rule is CHECKED exact |
| host | IPC 6 floor, two store-data ports | i9-10900K, a Skylake core: 4-wide rename, one store-data port |
| added work a step | +25 (floor) / +35 (realistic) instructions | **+57.4 to +82.4 fused uops** (listed; the window-less part agrees with the measured L192 arm L) |
| ceiling, ms x1 | 5.8 | **+0.2** (PRICED, best listing, no spills, IPC 4) |
| realistic, ms x1 | 2.5 | **-1.5** (PRICED; range -0.9 to -6.4) |
| plausibility of >= 10.58 on x1 and held-out | | **0.01** |

The inventor's ceiling and saving are reproduced only as arithmetic on their own inputs (5.79 and 2.46). Those
inputs do not hold on this host or for this body, so the numbers are not PRICED. Even every elimination
mispredict removed at zero cost is 8.69 ms x1 at the vocab price, below the bar.

## 1. Reproduction of the counts

`python3 synth/C/scripts/ind_pesw.py` (inventor's script, rerun, 1.5 s):

- x1: steps 84,488; r2_E 56,069 (U_E share 0.3364); lt/gt/eq 0.2610/0.4222/0.3168; wx==0 0.2799, wy==0
  0.2805, both 0.1602; join 0.5998; cold 0.0590; back 37; self-close 0; collisions D=1..4
  0.0015/0.0030/0.0046/0.0057.
- held-out: steps 110,758 (1.31x a block); lt/gt/eq 0.3092/0.4698/0.2210; join 0.5384; cold 0.0367; back 20;
  collisions 0.0009/0.0014/0.0020/0.0025.

`python3 synth/C/scripts/ind_cgbranch.py`: removed kind + empty Bcm 0.762 (b1), 0.833 (b51: kind 0.426,
empty 0.407), 0.815 (b379); kernel 2060-2187 Bcm 0.810/0.862/0.843 a step. 0.833 x 3.65 ns x 2,668,970 =
8.11 ms x1 and 0.803 gives 7.83, as claimed.

My independent byte-accurate BM8 model (`ind_pesw_check.py`) equals `ind_elimsim` (steps and final pieces)
on all 16 captures and gives the same kind census.

**"BM8 72.6-79.1 Ir a step" does not measure the step.** `ind_cgsplit.parse` credits each file's
`<counts for unidentified lines in out_scratch_flat.rs>` row (19.6-20.9 Ir a step, location unknown) to
the file's last annotated line, 2738, which lies inside the cold range 2640-2760. The cold join is really
2.7-6.2 Ir a step. In one of six `callgrind_annotate` runs the Perl hash order also put the
"files could not be found" list after that file, and the parser credited it to line 2738 too
(+48,054 Bcm on b1). `ind_pesw_uops.py` carries a corrected, deterministic parse (`PERL_HASH_SEED=0`,
separators end the line context, unidentified rows kept apart). Three runs gave identical output. The shipped
hot step is **49.9-52.0 Ir, 10.0-10.4 branches, about 39.8-41.6 fused uops** (lines 2060-2245).

## 2. Exactness: the stated rule is refuted

`ind_pesw_check.py` runs PES-W with a real register TailWindow: per side, D ids of the prev chain plus the
head's cached (width, word), refilled after the step's stores. `ind_pesw.py` reads each next tail from memory
after the stores, so its `exact True` never exercises a cache. The unified predicated update,
hoisted anchors, DUMMY unlink and branch-free join are as specified. Every block compares the whole arena,
the live tape [0, stop), stop, failed, steps and remaining rows with BM8.

- **Stated rule** (the census rule of `ind_pesw.py`: reload when the moved node lands in a window):
  7 of 8 x1 and 7 of 8 held-out blocks are wrong at every D = 1..4, and 2,198 (block x tape) runs are wrong
  in the small suites. The rule misses one case. On an equal step with x = prev(y, 1), y leaves both orders,
  so side 1's new tail is x itself, whose width and word the step has just rewritten. The cached head of
  side 1 still holds x's old pair. The moved node does not land in a window; it is the window's head. This
  happens on 36 x1 steps (0.0004 a step), 9 held-out and 2,092 small-suite steps.
  - Capture counterexample, dev-b25 step 7,212: eq, x = 757 = prev(y = 653, 1), w = 470, new word 4,732,579;
    cached head (470, 1,584,976), memory (470, 4,732,579). Final bands: 4,295 each, 43 differ. The first
    differing band is 17: word length 180 shipped, 174 PES-W. Output mass sum w(len+1) is 897,145 against
    n = 899,965, so 2,820 bytes of the block are lost.
  - Smallest counterexample (exhaustive suite), L = (1,0,0), p = 0, LIMIT 1, strips [[1,0,2,0]]: at step 2,
    eq, x = 1 = prev(y = 3, 1), cached head (2, 524,288) against memory (1, 1,048,832). Shipped bands
    [(1,[0,0])]; PES-W [(1,[0,0]),(1,[0])]. Next: L = (0,1,0,0), shipped [(1,[]),(1,[0,0])], PES-W
    [(1,[]),(2,[0])].
- **Repaired rule (CHECKED, not PROVED).** This combines four fixes:
  - C1: when base is in W_s[1..D-1], branch and reload side s.
  - C2: when W_t[0] == P for t in {0, 1}, select the cached head to (w, word). Equivalently, keep no cached
    head and load ww(W_t[0]) after the stores, at an address known a step ahead ("noHD" below).
  - back and x == y exit to the shipped code and reload.
  - the anchor is read with two u16 loads.

  It is exact at D = 1..4 on 16/16 captures, on a 4,096 B tape with failures, and on all 4,856 small
  blocks: every binary column n <= 8, ternary n <= 6, the fixed suite, periodic q3x7 to q13x6, Fibonacci 233
  and 610, Thue-Morse 256, 60 seeded run-structured texts, LIMIT 1/2/4/16, tapes 4,096 and 300 B; 63,873
  steps, 2,307 self-closes, 25,467 back exits. Every step also asserts that each window equals the true prev
  walk and each cached head equals memory. The stated rule plus the C2 select alone is exact everywhere too,
  so C2 is the one missing piece.
- Real reload rate. At D = 2, C1 fires on 0.0006 of x1 steps (0.0004 held-out), not the 0.0030 census: most
  census "collisions" are windows that the shift repairs by itself. The C2 select runs on every step and
  changes the cached head on 0.0003 + 0.0004 of them.
- **The hoisted u32 anchor load fails store forwarding** on 0.4902 (1-step window) to 0.5493 (2-step) of
  x1 steps, and 0.5670/0.6154 held-out, because earlier steps wrote those link halves as u16 stores. Two u16
  loads, as BM8 does, have zero failures (0.496 forwarded a step). At about 12 cycles a failure, the u32 load
  would add about 3.2 ms x1. My listings use the two u16 loads.
- B5 notes for any implementation:
  - The second unconditional 32 B store must go to stop + (both ? m : 0), with the cold branch before the
    stores. With one empty word and one long word (m up to 8,191), a store at stop + m passes limit + 32.
  - Empty-word 32 B loads read v[0..32), which is in bounds.
  - DUMMY must be a spare id or a scratch address: at NARROW_NODES = 65,536 there may be no spare id.

## 3. Pricing on the actual host (PRICED unless marked)

`python3 synth/C/scripts/ind_pesw_uops.py`. Host facts: the i9-10900K is a Skylake core
(`map/prices.md:14`; `vocab/prices.md` "a 4-wide core"). It renames 4 fused uops a cycle and has one
store-data port. One added fused uop a step costs 0.1367 ms x1 at that floor (0.0911 at the inventor's IPC 6).
Their own counts at the true floor give a ceiling of 4.67 and 1.76 realistic (IPC 3.17).

The listed body is one D = 2 step as specified, plus the two repairs:

| listing | fused uops | added over BM8 (41.63) | CEILING (IPC 4, pool 0.833) | realistic (IPC 3.6, pool 0.803) | realistic (IPC 3.17) |
|---|--:|--:|--:|--:|--:|
| TIGHT-noHD (no cached heads, no C2) | 99 | +57.4 | **+0.24** | -0.92 | -2.10 |
| TIGHT (most flag and value reuse, no spills) | 103 | +61.4 | -0.31 | -1.53 | -2.79 |
| FLOOR | 114 | +72.4 | -1.81 | -3.20 | -4.69 |
| PLAIN (FLOOR + spills) | 124 | +82.4 | -3.18 | -4.72 | -6.41 |

The break-even is 59.4 added uops a step at IPC 4 with the ceiling pool. The item lists are in the script.
TIGHT's 103 uops, every step, against BM8's 41.6 hot uops in total:

- common work (compare, min, flags, range guard, x == y): 9;
- mover selection and the unified move (P/base/pP/side selects, back test, anchors, Qa, node offsets, six
  stores including the DUMMY unlink): 33;
- the unconditional join, whose cold guard now needs `both` and which adds three selects and junk stores: 28.
  BM8 executes its join on 0.60 of steps;
- the tails (differences, flags, six selects): 14;
- window-only work: 19 (C1 3, C2 4, the two refills 12).

**Cross-check against a measurement:** L192 arm L, the same branchless type/equality/empty step without a
window, measured Ir 128.0 against 87.7, +40.3 a step (journal 2026-12-18 round 3:130). TIGHT minus its
window-only items adds +42.4. The +25/+35 in the candidate is below what the window-less half alone measured.

No listing fits the registers. Loop-carried state at D = 2 is x, y, aw, bw, wx, wy, left, stop, four
window ids and two cached heads, plus the arena and tape bases: 16 values against 15 usable GPRs, before at
least 6 temporaries. Spills or xmm parking are unavoidable (the stops-b.md:1036-1039 class). The no-spill
rows are optimistic.

Sensitivities (UNKNOWN class):

- **Predictor.** On BM8's own branch stream (`ind_pesw_predictors.py`), the removed branches mispredict
  0.856 (bimodal), 0.562 (gshare-16) and 0.574 (TAGE model) a step on x1, and 0.899/0.528/0.547 held-out.
  Callgrind gives 0.762-0.833. Callgrind's weak predictor is worse than a static one on b1's wx == 0 branch.
  If the i9 predicts like the history models, the pool is 5.5-5.6 ms and the best ceiling is -2.3 to -2.4.
- **Mispredict price.** The induction topdown (live.md:411: 28% of slots on bad speculation at 97.617 cycles
  and 1.2112 misses a step, 0.5.33) implies 4.62 ns a miss. Then the best ceiling is +2.40 and TIGHT realistic
  is +0.56. Every elimination mispredict at that price is 11.00 ms. That clears the bar only at zero added cost.
- **Non-additive bound.** BM8's in-situ step time minus PES-W's pure issue time (no latency, no stall).
  BM8 is 6.8-9.2 ns a step (`vocab/prices.md:124`, derived).

  | PES-W listing | 6.8 ns | 7.8 ns | 9.2 ns |
  |---|--:|--:|--:|
  | TIGHT-noHD at IPC 4, no spills | +3.83 | +6.50 | **+10.23** |
  | TIGHT-noHD + 6 spill uops at IPC 3.4 | +0.42 | +3.09 | +6.83 |
  | PLAIN at IPC 3.4 | -2.63 | +0.04 | +3.77 |

  The bar is not reached even in the corner: zero stalls, a sustained 4 fused uops a cycle, no spills, and
  BM8 at the top of its derived range. The corner also runs against every measured branchless arm of this
  family: L192 arm L 1.457x/1.489x, L224 BM1-BM6 1.05-1.33x.

The window refill keeps a cmov on an address chain. W_tB' = adv ? prev(W_tB) : W_tB, and a cmov waits for
both operands. Each side therefore pays one hop plus one cmov every step: 6 cycles from L1, about 20 from L2
at 10t. That is below the listing's issue time at D = 2, so it does not bind. It is still longer than BM8's
predicted chain of about 0.74 hops a step, so the window brings no MLP.

Store port: PES-W issues 6.0 arena stores and 1.88 32 B stores a step (0.80 of them junk on x1, 0.92
held-out); BM8 issues 7.3 and 1.2. That is about 8 store uops in at least 25 cycles, so the port does not
bind. The inventor's "two store-data ports" is wrong for this host, but their conclusion holds.

## 4. Charges the candidate missed

1. The host width: 6 to 4 costs +1.1 ms on their own counts.
2. The instruction delta: +25/+35 becomes +57.4 to +82.4, which is 7.85 to 11.3 ms x1 at the IPC-4 floor.
   This decides the body. It is the measured I3 cost plus the window's own 19 uops a step, charged on every
   step, because the window is maintained on every step.
3. Store-forwarding failures of the u32 anchor load: 0.49-0.62 a step, about 3.2 ms x1, avoidable with two
   u16 loads (+1 load uop, inside the listings).
4. The C2 correction (+4 uops), or the noHD form. Without it the body is wrong.
5. Spills and register pressure: +6 to +10 uops, 0.8 to 1.4 ms at IPC 4.
6. Bookkeeping, charged on the whole set:
   - window ids and heads, refilled every step;
   - C1 reloads, 0.0006 a step x (3.65 + 2 x 3.91) ns = 0.018 ms;
   - back exits to the shipped code, 0.00044 a step, 0.013 ms (about 40% of steps on small periodic
     blocks, where PES-W degenerates to the shipped path);
   - the DUMMY unlink target.
7. Unchanged and therefore not credited: residual guard and cold-path mispredicts (about 0.05 a step in both
   bodies), the cold put path, first touch, CRC, RLE1 and fallback. The outputs are identical and nothing new
   is allocated. The junk stores land on already-touched scratch past stop.
8. Held-out: the per-step economics are the same or slightly worse (join 0.538, junk 0.923 a step, history
   predictor pool 0.53-0.55), so the held-out ceiling is also about 0.

## 5. STOP records this repeats

- **L192 I3 (arm L), stops-c.md:291-302, KILL.** Branchless type, equality and empty-word selection with a
  self-linked dummy node: +40.3 Ir a step, mispredicts 0.77 to 0.53, time 1.457/1.489. PES-W steps (1)-(4)
  are this mechanism. The window removes one binding cost, the CHAIN of a cmov-gated next-tail load. It keeps
  I3's instruction cost and adds its own, and that becomes binding instead.
- **L224 BM1-BM6, stops-c.md:314-319, KILL (CHAIN).** Partly removed: the compare's inputs are now register
  selects. The refill address is still a cmov output (one hop plus one cmov a step), which does not bind at D = 2.
- **L192 I7 (arm T), tails in registers, 1.048/1.045.** The window extends it. I7 alone gained nothing.
- **L225 BM7/BM9/BM10, stops-c.md:320-325 (MEM, store port).** Not repeated: about 8 store uops a step.
- **stops-b.md:1036-1039 (register pressure; L182: 11 to 56 insns a step, 5 spills, 6 CMOVs on the serial
  step).** Repeated: 16 loop-carried values plus temporaries.
- **stops-c.md:807 (static-model gains that never reached silicon, llvm-mca L230).** This bears on the
  inventor's proposed next action, an llvm-mca bound: it can kill the body but cannot qualify it.

## 6. Novelty and duplicates

TailWindow is a genuinely new representation: a register lookahead of the next D prev-chain nodes of each
side, with the head's cached (width, word). So recombination is false. Steps (1)-(4) recombine I3 and L224
BM2 (selects plus a dummy node). The stated fact is confirmed: invalidations are rare (C1 0.06% of steps at
D = 2). That fact makes the window cheap to keep valid, not cheap to run. Keeping the window costs 19 uops
every step, and the select-based step still costs I3's instructions. No pool entry shares the mechanism
(c1-c4 are the MTF/RLE2 AVX2 floor, the two-loop front, RawRuns->Syms and the built-table cache).
TailWindow's registration in `synth/types.md:30` should note that a cached head must be corrected when
W_t[0] is the step's mover (C2), and that the "collision" rates there overstate the reloads that are needed.

## 7. Plausibility, refine hint, next action

- Plausibility of saving >= 10.58 ms on x1 and held-out: **0.01** (uncertainty 0.02). Under PRICED, removing
  every elimination mispredict for free is 8.69 ms. Only the non-additive zero-stall corner, at a BM8 step
  above the vocab's 9.2 ns range, reaches the bar.
- Kept for composition? Its PRICED realistic is negative (-0.9 to -6.4). It is positive only under the
  UNKNOWN non-additive model with an in-situ BM8 step of at least 7.8 ns (+3.1 at TIGHT-noHD with spills
  at IPC 3.4).
- **Refine hint / next action:** do not build it, and do not llvm-mca it for the bar. The one input that
  decides it is an i9 split of the in-situ 0.5.35 eliminate step per step: cycles, uops issued, and
  bad-speculation and backend-bound slots (the stage-counters recipe, a principal decision). If BM8 runs at
  7 ns a step or less, or shows less than about 10 cycles a step of non-issue, non-flush stall, PES-W is dead
  under every model. If it shows more, the exact TIGHT-noHD form (C1 reload, no cached heads, two u16 anchor
  loads, clamped unconditional join) is worth one arm in the existing elim-screen harness, for composition only.

## 8. Witnesses

All paths are under `research/explorations/paid-inversion-climb/synth/C/scripts/`. Inputs are the 16 captures
(`captures/`, pin 10ffe9de12b6), `bulk-operation-synthesis/blocks.py`, and the callgrind profiles
`/home/user/scratch/pic/calib/cg-b{1,51,379}.out`.

```
python3 ind_pesw.py            # inventor's census (reproduced; figures in section 1)
python3 ind_cgbranch.py        # removed Bcm 0.762 / 0.833 / 0.815 a step
python3 ind_pesw_check.py      # 45.7 s: exactness, census, forwarding; key lines:
  x1: steps 84488; BM8 model == ind_elimsim (steps, final pieces) True; lt/gt/eq 0.2610/0.4222/0.3168
     fixed rule exact ... D=1 True D=2 True D=3 True D=4 True; 4096 B tape (failures) exact True
     spec rule exact: D=1 False (bad blocks 7) ... D=4 False (bad blocks 7); spec rule + C2 select exact: True x4
     C1 (branch, reload) per step: D=1 0.0000 D=2 0.0006 D=3 0.0014 D=4 0.0023; spec census 0.0015/0.0030/0.0046/0.0057
     C2 (select): P == W_t[0] non-advancing 0.0003/step; eq with x == prev(y,1) 0.0004/step (36 steps)
     32 B stores 1.881/step, junk 0.800; pesw_u32 forwarding failures 0.4902 (1 step) / 0.5493 (2 steps); u16: 0
  dev: ... spec rule bad blocks 7 at every D; first failure dev-b25 step 7212; u32 failures 0.5670 / 0.6154
  small suites: 4856 blocks, 63873 BM8 steps (self-close 2307, back 25467, eq with x == prev(y,1) 2092)
     D=1..4: fixed rule mismatches 0; spec rule mismatches 2198; spec + C2 0; smallest L=(1, 0, 0) p=0 LIMIT=1
python3 ind_pesw_check.py cex  # 0.35 s: the counterexamples of section 2 with bands
python3 ind_pesw_uops.py       # 3 s: corrected callgrind parse, listings, the table of section 3, sensitivities
python3 ind_pesw_predictors.py # 27.8 s: bimodal / gshare-16 / TAGE models of the removed branches
  x1 pooled: bimodal 0.856/step  gshare16 0.562/step  TAGE 0.574/step
  dev pooled: bimodal 0.899/step  gshare16 0.528/step  TAGE 0.547/step
```

## 9. Search effort (separate from charged CPU and wall time)

Check scripts' run time: ind_pesw_check.py 45.7 s (all), 0.35 s (cex); ind_pesw_predictors.py 27.8 s;
ind_pesw_uops.py about 3 s (six callgrind_annotate runs); inventor scripts 1.5 s and under 1 s. Nothing
was compiled or measured on the i9; no new body has a wall time.
