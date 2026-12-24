# INV1 induction: inventor for the induction-compute cell (Strips->Induced 31.9, Arena->Induced 22.09)

Status: COMPLETE (build-free). Two results: **IND-1 PES-W**, a new operation and a new representation that remove
the elimination's kind and empty-word mispredicts without the BM1-BM6 chain (marginal, ceiling 5.8 ms x1, realistic 2.5, kept for
composition), and **IND-STOP**, the single-body STOP for the cell with its class bounds.
Build-free: Python 3 on the shared captures and the existing callgrind outputs only; nothing compiled.
Pins: decoder origin/master `10ffe9de12b6` (shipped source /home/user/scratch/pic/base/src); captures per
`../../captures/MANIFEST.json` (16 blocks: 8 x1, 8 held-out dev); callgrind outputs of the base arm, BM8 default
build, `/home/user/scratch/pic/calib/cg-b{1,51,379}.out` (`../../captures/callgrind.md`).
Evidence classes are kept apart: PROVED (Lean or exhaustive check), PRICED (counts x measured prices, a lower bound only
where stated), UNKNOWN. Search effort (script run times) is reported separately at the end; no body here has a wall time.

## Cell and budgets

- Strips->Induced: arena 9.819 + eliminate 32.666 = 42.485 ms x1; budget after the bar 31.905 (42.26 ns a strip).
  A 10.58 ms saving is 24.9% of it.
- Arena->Induced: eliminate 32.666; budget 22.086 (8.28 ns a step over 2,668,970 steps). 10.58 ms is 32.4% of it.
- **Both stage prices are stale** (`map/prices.md:52-53`): they are 0.5.33 (pin 3271d52f) and 0.5.35 ships elim-v6b
  and atlas-elim-bm8. Derived, not measured:
  - lower: the BM8/A kernel ratio 0.5558 (default) / 0.6116 (jcc32) gives eliminate 18.2-20.0 ms x1 if the in-situ
    stage scales like the kernel;
  - upper: the measured par_fused whole-call effects V6b 0.9783 and BM8 (D1+D9) 0.9905 on 99.10 ms wall are about
    2.15 + 0.94 ms wall, 8.0 ms x1 at 0.385 ms wall per ms x1; if all of it left elimination, eliminate is 24.6 ms x1.
  - So **corrected eliminate is 18.2-24.6 ms x1, 6.8-9.2 ns a step** (stale 12.24). Every elimination-proportional
    saving priced on 32.666 is overstated by 1.33-1.80x. Unresolved until a 0.5.35 direct-route split exists
    (`map/prices.md:536`).

## STOPs read for the cell (binding cost)

Records (map/stops-a.md, stops-b.md, stops-c.md; live.md; the journals they cite):
- L4 `rauzy-census` STOP: steps = r2_E + U_E with the proved single-cell floor r2_E = 1,831,217
  (`docs/journal/2026-11-24-algorithm-level/rauzy-census/results/README.md:80`); best order −16.69% steps; even at the
  floor with zero overhead 2.65% of 1-worker wall (< 3%). [step-count ceiling]
- L14 LIMIT sweep, L147 residual elimination (+13.03 M steps), L152 interval-first order, L104 Open^2. [more steps or
  downstream cost]
- L16 `rauzy-output` Idea 3: 50% of step time is join; prefetch +14%, hoist +22%, 2/4-way interleave +23%/+65% even
  in L2. Binding: join ALU + mispredict + L1/L2 throughput, not load latency. [the literature map's "no record" for
  two-block AMAC is wrong: L16 measured it, old era, branchy kernel]
- L224 BM1-BM6 cmov on aw.cmp(bw) (BM2 full 3-way cmov + dummy pop 1.2302/1.2602 vs V6). Binding **CHAIN**: the cmov
  puts the compare on the next-node address chain. Recorded rescue: interleave two blocks (untested).
- L225 BM7/BM9/BM10 speculative 16/32 B tape stores on empty words. Binding **MEM**: Skylake's single store port;
  they still branched on emptiness (+1.92% Bcm). Subsumed by BM8 (shipped).
- L237 register-resident loop state (0.9928 1T, cycles barely moved). L166/L179 packed/direct ties. L125 A6b register-
  cached elimination. L172 two-stack selector. L165 strict-phase loop. [kernel reshuffles at about 1%]
- L192 instruction count: −35.6% Ir gave 0.999 time (old kernel). [issue is not the binding cost alone]
- L246 strip-without-arena-node STOP (arena-free about 2.2 ms); #3922 induction-setup keepers (C1_direct −20..−26% of
  classic construction, R2_raw, S3/S7 seal) and program-retained-ranks (about −44% of construction) are registered
  elsewhere. [arena ceiling]
- L247 Schur-T literal-overlap pre-induction: elim-only 0.8044x but sweep 32.10 + build 11.26 µs/blk against −26.73
  µs/blk; rescue needs no separate O(s) pass. Theory C3 strip towers: 4.2 ms STOP. Batching/Zorich ≤ 2.84 ms.
  L282 nested strip composition. [count changes pay their own construction]
- live.md: no hold on arena or eliminate; #3940 holds Pass 1 / run records / ret_start (neither candidate here
  touches them; PES-W reads the Arena only).

## Simulation of the shipped kernel on the captures

`synth/C/scripts/ind_elimsim.py` (copy of `INV1/scripts/elimsim.py`) replays the shipped node build
(out_scratch_flat.rs:487-640) and `eliminate_narrow_bm8_avx2` (:2060-2187). It matches
`research/cost-map/results/block-costs.tsv` exactly (init nodes, steps, puts, put bytes, kinds, final nodes) on all
8 x1 blocks and conserves mass on all 16. Example x1-b1: 3,448 strips, 7,786 nodes, 11,215 steps
(lt/gt/eq 2,502/4,085/4,628), 7,334 joins, 150,255 put bytes, 3,158 final nodes.

Shipped per-unit work at BM8 (callgrind, screening only; `ind_cgsplit.py`, `ind_cgbranch.py`):

| block | arena Ir/strip (+links) | arena Bcm/strip | elim Ir/step | elim Bcm/step | kernel kind+empty Bcm/step |
|---|---:|---:|---:|---:|---:|
| x1-b1 | 137.1 (+71.1) | 0.639 | 79.1 | 0.867 | 0.762 (kind 0.394, empty 0.367) |
| x1-b51 | 160.8 (+87.9) | 0.421 | 72.9 | 0.892 | 0.833 (0.426, 0.407) |
| x1-b379 | 156.1 (+84.3) | 0.493 | 72.6 | 0.869 | 0.815 (0.422, 0.392) |

Per kernel line (b1, Bcm/step): wx==0 0.268, wy==0 0.099, aw<bw 0.187, aw>bw 0.207, inline guard 0.040, loop/range/x==y
0.005. The three-stage callgrind total (1.25/step on b1) agrees with the i9's 1.2112 br-miss/step for the same three
stages at 0.5.33, so the simulated rates are a fair aggregate proxy; the i9 split per branch is UNKNOWN.

## Candidates

### IND-1 PES-W: predicated elimination step over register tail windows

- **Signature:** Arena -> Induced (reads Arena, writes Induced; same artefacts as the shipped eliminate; new state
  TailWindow, registered in `../types.md`). root_sig: Arena->Induced (eliminate). Replaces: eliminate (only).
- **Mechanism.** One data-flow body for all three kinds; only rare exits branch.
  1. Flags lt = aw<bw, gt = aw>bw, eq. Mover side s = gt, mover P = gt ? y : x, base = gt ? x : y.
  2. Anchor loads hoisted ahead of all stores: Qa = gt ? x : (eq ? prev(y,0) : y), nq = gt ? next(x,1) : next(y,0)
     (one u32 load of the base's side-s link word gives both halves). Back exit if prev(P,s) == base (the shipped
     ny==0 / nx==0 / ny0==0 case) takes the shipped code for that step.
  3. Unified side-s move with no kind branch: next(pP,s)=0; (prev,next)(P,s)=(Qa,nq) as one u32 store;
     next(Qa,s)=P; prev(nq,s)=P (nq == 0 writes the sentinel, restored at exit as shipped); width/word(P) as one u64
     store; eq's side-1 unlink as next(eq ? prev(y,1) : DUMMY, 1) = 0, DUMMY one extra arena node.
  4. Join without the empty branches: both 32 B words loaded and stored unconditionally at `stop`, `stop += (wx&&wy)
     * (m+n)`, word = wx==0 ? wy : wy==0 ? wx : new (cmov). The > 32 B / limit guard stays a branch (rare, as shipped).
  5. **TailWindow (new representation):** per side the next D nodes of the prev chain, with the head's width and
     word, preloaded. Next tails are register selects: x' = (lt|eq) ? W0[0] : x, aw' = (lt|eq) ? width(W0[0]) : aw−bw
     (symmetric for y, bw), so the compare selects among preloaded registers instead of gating a load address. The
     advanced side shifts and refills its last entry (one prev hop, D steps of slack). A step that inserts the moved
     node inside a window (or moves a window node) is a collision: a rare branch reloads the window.
- **Fact that makes it cheaper:** windows are almost never invalidated. On the captures the moved node lands inside
  the window on 0.15% / 0.30% / 0.46% / 0.57% of x1 steps for D = 1..4 (held-out 0.09 / 0.14 / 0.20 / 0.25%). That
  removes the binding cost of L224 (the compare on the next-node address chain) inside one block: the loop-carried
  chain becomes cmp -> cmov -> sub (about 3 cycles), and each prev hop has D steps to land. L224's recorded rescue was
  two-block interleaving; this is a different escape and needs no second block or extra registers for one.
- **Exactness:** exhaustive on the 16 captures: the unified predicated update with hoisted loads, dummy store and back
  exit reproduces the shipped replay exactly (steps and every final piece, width and word), `exact True` 16/16.
  Back exits are not zero (37 of 84,488 x1 steps, 0.044%; 20 of 110,758 held-out), so the exit is needed. Not PROVED
  in Lean; UNKNOWN for blocks outside the captures beyond the code argument (each predicated store equals the
  branch's store when its predicate holds, otherwise hits DUMMY or rewrites a value the shipped code also writes).
  T.possible does not apply (same reads and writes as eliminate).
- **Counts** (`ind_pesw.py`; x1 sample of 8 blocks, 84,488 steps; held-out 110,758): kinds lt/gt/eq 0.261/0.422/0.317
  (held-out 0.309/0.470/0.221); wx==0 0.280, wy==0 0.281, both 0.160; joins (both non-empty) 0.600 (0.538); cold
  joins > 32 B 0.059 (0.037). Mispredicts removed (callgrind kernel lines 2093/2095/2115/2132): 0.762-0.833 a step.
- **Charged cost, itemised (x1, 2,668,970 steps; ns at 4.89 GHz, the i9 clock implied by 97.6 cycles/step = 53.25
  ms for the three stages):**

| item | count / step | price | ms x1 floor | ms x1 realistic |
|---|---|---|---:|---:|
| removed: kind + empty mispredicts | 0.833 (ceiling) / 0.803 (mean of b1, b51, b379) Bcm | 3.65 ns | −8.11 | −7.82 |
| added: predicated paths (all-kinds move, P/O/Qa/nq selects, side addressing) | +12 / +18 instr | 1/IPC | +1.09 | +2.73 |
| added: unconditional join on the 0.40 of steps that skipped it (2 loads, 2 x 32 B stores), word/stop cmov, less the 2 removed tests | +7 / +9 instr, +0.8 stores | 1/IPC; 2 store ports | +0.64 | +1.36 |
| added: TailWindow shift, refill hop, collision compare (both sides, every step) | +6 / +8 instr | 1/IPC | +0.55 | +1.21 |
| collisions at D = 2 (mispredict + window reload) | 0.0030 | 3.65 + 2 ns | +0.05 | +0.05 |
| back exits | 0.00044 | 3.65 ns | +0.004 | +0.004 |
| DUMMY node, 32 B more tape slack | 16 B + 32 B a block | — | 0 | 0 |
| **net** | +25 / +35 instr over BM8's 72.6-79.1 Ir | | **−5.78** | **−2.47** |

  Instruction prices: floor IPC 6 (the core's allocation width; at about 11 stores a step the two store-data ports
  need 5.5 cycles, under the issue time), 0.0910 ms x1 per instruction a step; realistic IPC 3.6, between the floor
  and 3.17, the non-mispredict IPC of the three induction stages on the i9 (240.6 insns, 97.6 cycles, 1.2112 misses a
  step at 0.5.33, 17.9 cycles a miss at the implied 4.89 GHz), 0.1516 ms x1 per instruction a step. At IPC 3.17 and
  +39 instructions the realistic saving falls to about 1.0 ms; at IPC 4 and +32 it is about 3.4.
  **Bookkeeping (state rule):** TailWindow is produced on every step on both sides (shift + refill, charged on all
  2.67 M steps, including the 0.70 of steps that advance one side only) and consumed by every step's selects;
  collisions and back exits are charged on the whole set; no saving is credited to a subset. Bookkeeping (window,
  collisions, back exits) = 0.60 ms x1 floor, 1.26 realistic, inside the net above.
- **Savings:** ceiling **5.8 ms x1**, realistic **2.5 ms x1** (range 1.0-3.4). Against corrected eliminate (18.2-24.6)
  the realistic saving is 10-14% of the stage, the ceiling 24-32%. Held-out: steps per block 1.31x the x1 sample
  and a more entropic kind/empty mix (lt 0.309, wx==0 0.309), so the removable pool is likely >= 1.31x per block;
  held-out per-branch Bcm is UNKNOWN (no dev callgrind).
- **Uncertainty 0.6, plausibility 0.25.** Risks: BM2 (3-way cmov + dummy pop) was 1.23-1.26x slower; part of that may be
  instruction overhead rather than CHAIN, which windows do not remove. The i9 per-branch mispredict split is UNKNOWN.
  Stores rise from about 8.6 to 11 a step (BM7-BM10's Skylake store-port binding should not apply to the i9's two
  store-data ports; UNKNOWN until run). Register pressure: 14 live GPRs at D = 2 with ids only in the window.
- **Prior records / STOP it might repeat:** L224 (cmov kind; binding CHAIN removed by TailWindow: say how above), L225
  (speculative stores; here the emptiness branch is removed too, and the store-port binding is a Skylake fact), L237
  (register state alone), L16 (latency hiding: PES-W hides nothing, it removes mispredicts and keeps the chain short).
- **Novelty:** new-operation (unified predicated move with hoisted anchors and a back exit) plus new-representation
  (TailWindow). Not a recombination: no catalogue operation has a kind-free step or a tail cache.
- **Witness:** `python3 research/explorations/paid-inversion-climb/synth/C/scripts/ind_pesw.py` (16 captures, pin
  10ffe9de12b6 semantics): `x1: steps 84488 r2_E 56069 ... back 37 self_close 0 exact True`, collisions D=1..4
  0.0015/0.0030/0.0046/0.0057; `dev: steps 110758 ... back 20 exact True`, collisions 0.0009/0.0014/0.0020/0.0025.
  `python3 .../ind_cgbranch.py`: removed Bcm 0.762 (b1), 0.833 (b51), 0.815 (b379) a step.
- **Next action (cheapest raise-or-kill):** a throughput bound of the PES-W loop body against the shipped BM8 loop
  body under llvm-mca for the i9's core (hand-written body; the BM8 body from objdump of the existing base binary). If
  the PES-W block throughput exceeds about 22 cycles a step (BM8: about 17.8 non-miss + 14.3 miss cycles), kill;
  otherwise it earns a kernel bench on the shared replay harness (L2-warm, the 233-block captures), then the i9.
- **Verdict: marginal.** Ceiling below the bar; the strongest kind-free elimination step on record and the natural
  partner for any composite that also cuts steps or construction.

### IND-STOP: no single body in the cell clears the bar at corrected prices

- **Signature:** Strips->Induced and Arena->Induced (the whole cell). root_sig: Strips->Arena->Induced.
- **Bound by mechanism class** (each a ceiling: every term at its floor, zero bookkeeping):

| class | bound | x1 ms | status |
|---|---|---:|---|
| 1. fewer steps (orders, pre-contraction, Schur-T, C3, SLP) | U_E share × eliminate; U_E = 1 − r2_E/steps = 0.3139 (233 blocks; captures 0.336 x1, 0.349 held-out) | 5.7-7.7 corrected, 10.25 stale | PROVED floor (census README:80; steps >= r2_E checked on 16/16 captures) × PRICED |
| 2. fewer mispredicts | all simulated elimination Bcm 0.867-0.892 a step × 3.65 ns | 8.45-8.69 | PRICED (callgrind rate; i9 split UNKNOWN) |
| 3. fewer instructions | eliminate − class 2 − a 1.5 ms uop floor (about 16 uops a step at IPC 6) | 8.3-14.4 | not killed by arithmetic: killed by records L192 (−35.6% Ir, 0.999 time), L237, L16 (binding is join ALU + throughput) |
| 4. cheaper arena | whole stage less a write-once floor (1.8 M nodes, 4 words each, 2 stores a cycle, about 1.5 ms) | 8.3 stale (8.3-11.9 if the stage is priced from callgrind, 208-249 Ir and 0.42-0.64 Bcm a strip, at IPC 4-3; UNKNOWN) | PRICED; L246 arena-free about 2.2 realistic (the stores are the cost) |

  Classes 1 and 2 are below 10.58 by arithmetic (class 1 even on the stale 32.666: 10.25); classes 3 and 4 have
  arithmetic ceilings that can pass the bar at the dear end of the price range, and are closed by measurement records
  instead. A body that combines classes pays each class's own work. The best realistic, charged savings on record:
  census orders are negative (the best order costs 831 ns a step to compute, the cheapest online one 160, against
  24.6; census README:23), PES-W 2.5, Schur-T fused into the image pass at most about 1 (its merge is the cost), and
  the construction keepers 2.0-4.3 (C1_direct, program-retained-ranks; registered elsewhere, not new). New parts alone
  sum to about 3.5 ms; with the registered keepers 5.5-7.8 ms, under the bar.
- **What would reopen it:** (a) a 0.5.35 direct-route split showing eliminate >= 33.7 ms x1 (class 1 at its proved
  ceiling) or held-out eliminate >= 30.3 ms (U_E 0.349); (b) an i9 elimination mispredict rate >= 1.086 a step
  (class 2 >= 10.58); (c) arena >= 12.1 ms x1 at 0.5.35; (d) a composite whose charged realistic sum reaches 10.58.
- **What the map's conclusion missed here:** (1) the cell's prices are stale by 1.33-1.80x on elimination, which makes
  every elimination-proportional idea smaller, not larger; (2) mispredicts are the largest single pool in the cell
  (about 0.8 a step, 31-44% of a corrected step), and tail windows make a kind-free step possible without the L224
  chain (IND-1); (3) the back case is not zero on Wikidata (0.044%), so kind-free bodies need an exact exit.
- **Novelty:** none claimed for the bound (it is a STOP); the class-2 and class-4 bounds and the stale-price
  correction are new records.
- **Witness:** `python3 .../synth/C/scripts/ind_pesw.py` (r2_E/U_E per block and pooled, as above);
  `python3 .../synth/C/scripts/ind_cgsplit.py` (arena/elim/seal Ir and Bcm per unit, table above);
  `python3 .../synth/C/scripts/ind_cgbranch.py`; `python3 .../synth/C/scripts/ind_elimsim.py` (production-exact replay);
  prices `map/prices.md:52-53` and `vocab/prices.md` (branch_miss 3.65 ns).
- **Next action:** none in this cell until (a)-(d); hand IND-1 to the composition rank.
- **Verdict: stop** for single bodies.

## Verdict

The induction cell has no single body that clears 10.58 ms x1 at corrected prices (IND-STOP). Its largest pool is the
elimination's kind and empty-word mispredicts, which IND-1 PES-W removes exactly with a new kind-free step over
register tail windows (ceiling 5.8, realistic 2.5 ms x1); it is kept for composition, and its cheapest next step is a
build-free throughput bound before any kernel bench.

Search effort (not decoder CPU, not wall): `ind_pesw.py` 1.9 s, `ind_elimsim.py` 0.5 s, `ind_cgsplit.py` and
`ind_cgbranch.py` about 10 s each (callgrind_annotate), one machine, no build.
