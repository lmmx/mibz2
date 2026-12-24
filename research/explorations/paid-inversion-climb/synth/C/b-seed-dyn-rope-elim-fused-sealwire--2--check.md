# Check of C2 `join-log-replay-V4`: branch-free join log in elimination, replayed into the unchanged flat tape

Independent adversarial check of candidate 2 of [b-seed-dyn-rope-elim-fused-sealwire.md](b-seed-dyn-rope-elim-fused-sealwire.md)
(task seed-dyn-rope-elim-fused-sealwire), investigation `explore--paid-inversion-climb`.

- Build-free: Python 3 and numpy on the shared captures; nothing compiled, no capture rebuilt.
- Pins:
  - decoder origin/master `10ffe9de12b6` (source `/home/user/scratch/pic/base/src`);
  - shipped assembly: `objdump -d` of `/home/user/scratch/pic/arms/base/target-default/release/examples/pic_call`,
    `eliminate_narrow_bm8_avx2` at 0x64980-0x64e50 (same `out_scratch_flat.rs` as the pin);
  - captures per `../../captures/MANIFEST.json`; `research/cost-map/results/block-costs.tsv`; atlas via `../tools.py`;
  - repository HEAD at writing `f526da1f42`.
- The checker's scripts are in `scripts/` and import no inventor code except the shipped node build
  (`rope_elim.arena`, re-validated against block-costs.tsv below):
  - `jlr_check.py`: a byte-exact model of the shipped BM8 kernel and of V4 (tape offsets, 32 B overshoot stores,
    `FLAT_ESC` prefixes, the safe `put_cold` fallbacks, the LIMIT failure), exactness, counts, store-forwarding
    hazards and branch streams under three predictor models;
  - `jlr_possible.py`: `T.possible` tests of the V4 signature;
  - `jlr_cache.py`: an L1/L2 LRU model of one core over the exact access streams of both bodies;
  - `jlr_price.py`: the ledger.
- Search effort (about two minutes of Python CPU) is never charged. No body here has a wall time.

**Verdict: STOP.** The inventor said marginal, kept for composition.

- Exactness holds (CHECKED, no counterexample), and the counts reproduce exactly.
- The charged ceiling and the realistic saving do not reproduce. Charged completely, the ceiling is **5.19 ms x1**
  (4.83 held out) and the realistic saving is **-2.45 ms x1** (range -5.25 to -0.43; held out -3.58, range -6.85 to
  -1.20). It is negative over every predictor model and every price choice I could defend.
- Even the absolute bound misses the bar: everything removed at the inventor's own maxima, V4's whole in-loop
  sequence free and the replay at the inventor's 2.0 ms floor gives 10.05 x1 and 10.40 held out, against 10.58.
- The composition hook is false. V4 does not remove "about 20% of elimination's instructions from the dependent loop".
  The shipped forwarding/join section is 32.79 instructions a step (x1 mix), and V4's every-step sequence is 30-37.
- The binding cost is L202's: the in-loop work is moved into a post-pass that is not hidden.

## 1. Reproduction

**The inventor's numbers reproduce as arithmetic.** I reran its witness with the output directory redirected to the
scratchpad (`R.HERE = Path(scratch)`; the inventor's `out/` is untouched). The V4 entries are identical to the
committed `out/rope_price.json`:

- x1: G_copy 7.441, callgrind forwarding 3.447, replay floor 2.0, log floor 0.82, ceiling 8.068, estimate 0.812;
- held out: ceiling 8.352, estimate 0.548.

**The counts reproduce with independent code** (`jlr_check.py`, a byte-exact model of `out_scratch_flat.rs:2060-2187`,
`put_cold_bm8` :2683-2734, `copy_avx2_no_memmove` :2652-2671 and the safe put :86-118).

- Production match on 8/8 x1 blocks: steps, puts and put_bytes equal `block-costs.tsv`.
- x1 sample: 84,488 steps and 50,676 joins, 90.17% inline and 9.83% cold. Cold bytes are 59.45% of 948,218 put bytes.
  Empty-word steps are 40.02% (wx==0 28.0%, wy==0 12.0%).
- Held out: 110,758 steps and 59,636 joins, 93.2% inline. Empty-word steps are 46.16%.
- One log store a step. The log holds joins + 1 slots: 8 B a join, 57 KB a block on average. The largest x1 block
  has 12,619 joins, which is 101 KB or 25 pages.
- In-loop tape stores are 1.357 a step: two per inline join, plus 23,261 cold store operations over 84,488 steps. V4
  stores one packed 8 B slot or two 4 B halves a step, a change of -0.36 or +0.64 a step. The inventor's figure is
  -0.23.

**The charged ceiling and saving do not reproduce.**

1. **The ceiling's "log floor" omits most of V4's in-loop work.** It charges 0.82 ms, one store and 2 uops a step.
   The in-loop body V4 specifies takes 29 instructions on every step, plus the 3 spills the shipped section already
   carries. It loads wx and wy (2), decodes m and n (4) and forms s (1). `s_eff = sel ? s : 0` takes xor, mov and
   test/cmovz twice (6); the escape test 2; the handle `h = s<<19 | stop` 3; `wx|wy` 2; the select 2. The log slot is
   two 4 B stores (2), `cnt += sel` is cmp/sbb (2), `stop += s_eff` is 1 and `failed` is cmp/seta (2). That is 30 with
   BMI2 and no new spill, 33 with one spill pair for the log base or cnt, and 37 with four. At the 4-wide allocation
   floor this is 4.10 ms x1, not 0.82.
2. **The estimate credits in-loop work that V4 re-adds.** It credits 0.5 x G_copy = 3.72 ms. From the assembly the
   shipped forwarding/join section is:
   - 5 common instructions (0x64b00-0x64b14: cmpl, three spills, je);
   - +3 when wx==0, and +5 when wy==0;
   - 34 more for an inline join (0x64b1a-0x64baf);
   - about 135 more for a cold join (the tests, the call block at 0x64d6f-0x64d9d and put_cold_bm8 inclusive, 113-116
     Ir in callgrind).

   On the x1 mix that is **32.79 instructions a step**; on the held-out mix it is 28.71. V4's 30-37 changes the
   in-loop count by +2.8 to -4.2 instructions a step on x1 and -1.3 to -8.3 on the held-out mix. The held-out mix is
   worse because 46% of its steps are empty, and the shipped empty path is only 8-10 instructions.
3. **G_copy includes work V4 keeps.** G_copy contains the handle line 2108, which is 16.7-21.9% of COPY Ir. V4
   still computes the handle, now on every step.
4. **Five costs are not charged:**
   - the replay's store-forwarding stalls;
   - history interference in the predictors (the net branch gain is 75-98% of the gross forwarding misses);
   - the replay's guard and copy-loop branches;
   - the eviction of the arena by the replay before assign_bottom and the seal walks;
   - first touch of the log.

## 2. Exactness: CHECKED, no counterexample

| test | cases | result |
|---|---|---|
| E1 16 captures (8 x1, 8 held out): left, steps, failed, stop, every arena slot (prev and next on both sides, width, word) and the whole tape buffer, overshoot garbage included | 16 | 16 ok, replay identity True |
| E2a periodic and repetitive texts: BWT, strips (LIMIT 16, primary cut), shipped node build; 4 tapes each, from roomy to the minimum `FlatSlice::create` accepts (4,128 B) and to failure | 324 + 6 without strips | 324 ok |
| E2b random narrow_tests-style arenas with pre-existing long and escaped words, tapes 4,128 B to 512 KiB | 400 | 400 ok |
| E2c escape-targeted arenas (2-6 KiB pool words, so in-loop joins cross FLAT_ESC and later joins consume them) | 400 | 400 ok; V4's side table used on 240 successful (replayed) eliminations, 208 with side reads |
| LIMIT failure: (failed, left, steps, failing step) compared | 396 | all equal |
| E3 #4010 exhaustive small suite (every binary column n<=8 and ternary n<=6, primaries at start, middle, end and all for n<=6, strip limits 1 and 2) plus the 40-block fixed suite with the Lean witnesses | 4,516 blocks (601 without strips), 7,830 runs | 7,830 ok; 1,859 blocks with self-closing steps (multi-cycle LF), 4,208 joins |

- `T.possible` with JoinLog defined from each small block as V4 builds it:
  - Arena -> JoinLog: True; Arena + JoinLog -> Induced: True.
  - JoinLog -> Induced: **False**, and Induced -> JoinLog: **False**. Both are PROVED refutations on the suite.
  - So the log alone cannot feed the seal: the seal needs Arena', as the inventor's signature already says. The log
    is a genuine intermediate, not derivable from the output.
- Lean (PROVED, in the word model): `Elimination.lean:162-189` (`def step`) branches only on `x = y` and the widths
  `aw`, `bw`. The word update `w' := S.word x ++ S.word y` (:172) is never inspected, and `Cost.lean:53-63`
  (`stepKind`) is likewise a function of identity and widths only. Any word representation with the same lengths
  and concatenation therefore drives the same elimination. The tape-level facts (offsets, overshoot, prefixes,
  LIMIT) are what E1-E3 check.
- Code reading at the pin confirms the inventor's new fact. BM8 touches tape bytes only at:
  - :2103-2106 (inline loads and stores) and the cold call at :2110;
  - put_cold_bm8's prefix reads at :2697 and :2705 and its copies at :2731-2732;
  - the safe fallbacks at :2695, :2703, :2708 and :2726.

  Nothing reads the tape between the loop and `if e.tape.failed { return None }` (:676-686, the default path).
- RLE1, CRC, primary row and block edges: V4 changes no output-visible artefact. Tape, arena and failure step are
  equal, so the seal, wiring, chase, spelling, RLE1 and CRC see identical inputs. The primary cut, empty-strip
  blocks, all-thick runs and self-closing steps are inside E2 and E3.
- Native exactness stays UNKNOWN until a native differential. B5 points for any native body:
  - Skip the replay when `failed`, or it writes past `limit`.
  - Bound the log by the tape. Each join writes at least 2 B, so there are at most about 262 K joins at
    `limit = 2^19`: 2.1 MB a worker worst case, or a smaller buffer with a cut-over check.
  - The side table holds at most 64 escaped words.
  - Never form the log slot from one 8 B reload of the two spilled 4 B halves at 0x8/0xc(%rsp). That blocks store
    forwarding on every step, which is the L225-class risk the inventor lists as UNKNOWN.

## 3. STOP record

- **L202** (`map/stops-c.md:231-233`): count RMW moved out of the literal loop and summed from the records
  afterwards. "The in-loop RMW is hidden by out-of-order overlap ... but the post-pass is not hidden. Binding OOO +
  MOVE." V4 has the same shape and **does not remove the binding cost**: the replay costs its full issue time
  (2.75 ms x1 at the floor, 3.53 central), while the in-loop instruction count does not fall (section 1).
- **Live lesson 2** (`map/stops-c.md:823-826`): "removing branches that sit off the chain pays only when work is not
  added (BM8, PB6 kept)". V4's branches are indeed off the chain (`word` feeds only `set_word` and the next wx/wy;
  I checked the select is not on the x/y address path). But V4 adds the replay and a 30-37-instruction every-step
  sequence. Rows L192 I3 (branchless type/equality/empty-word selection: 45% fewer mispredicts, 46-49% slower), L224
  and L226 (two-pass page-batched branchless dispatch with buffered stores, KILL).
- Related:
  - L225 (`stops-c.md:320-325`): unconditional empty-step stores bound by Skylake's single store port. V4's two 4 B
    log stores a step are a milder form; the packed variant avoids it at +2 instructions.
  - #3823 P/H descriptors: deferred long joins, no gain.
  - Lesson 7, "work moves instead of disappearing" (L202, L237).
  - INV1 IND-1 PES-W (`../INV1/induction.md:77-155`): its step 4 is the same branch-free empty-word select with
    unconditional in-loop copies. V4's only positive term, the forwarding misses, is a subset of PES-W's removed
    mispredicts.

## 4. Ledger (x1 ms; held out in the second column of each pair)

Ceilings take every removed cost at the inventor's own maximum and every added cost at its floor. Estimates use
central values. Instruction counts come from the assembly (shipped) or the written sequence (V4). Branch misses come
from my three predictor models over the exact branch streams (`jlr_check.py`, shipped assembly branch order).

| item | ceiling x1 / held out | estimate x1 (range) | estimate held out (range) | class |
|---|---:|---:|---:|---|
| removed COPY-line work (inventor's G_copy maximum) | +7.44 / +7.18 | in the next row | in the next row | PRICED (inventor) |
| in-loop instruction change, shipped section 32.79 (28.71) -> V4 30 / 33 / 37 a step, 0.0512 ns each | V4 loop floor -4.10 / -4.96; FWD lines +0.98 / +1.17 | -0.03 (+0.38 .. -0.58) | -0.71 (-0.21 .. -1.37) | PRICED |
| forwarding branches: ceiling at callgrind-transfer gross; estimate the net over the whole V4 stream (loop + replay), mean of gshare-14 and TAGE-lite; range gshare-16 .. TAGE-lite | +3.45 / +4.17 | +1.60 (1.18 .. 1.76) | +1.57 (1.10 .. 1.74) | PRICED (model) |
| replay: 22 / 24 / 26 instructions an inline join, 130 / 140 / 150 a cold join, at IPC 4 / 3.5 / 3; STLF stalls 12 cycles per join with a blocked load <= 8 joins back (2.8% x1, 1.7% held out) | -2.75 / -2.61 | -3.53 (-2.75 .. -4.52) | -3.32 (-2.61 .. -4.23) | PRICED |
| loop locality: L1 misses on the chain -0.046 (-0.028) a step, L2 misses unchanged | +0.39 / +0.26 | +0.24 (0.09 .. 0.39) | +0.16 (0.06 .. 0.26) | PRICED (LRU model) |
| assign_bottom and seal walks: the replay's ~198 KB stream evicts the arena; L2 misses +81% x1 (3,069 -> 5,559 a sample), +141% held out | -0.21 / -0.38 | -0.63 (-0.21 .. -1.21) | -1.18 (-0.38 .. -2.20) | PRICED (LRU model) |
| log first touch, fresh call: 10 workers x 25 pages x 0.81 us | 0 / 0 | -0.10 (0 .. -0.20) | -0.10 (0 .. -0.20) | PRICED |
| FLAT_ESC side table and escape branch (0 events on 16/16; v_esc predicted) | 0 | 0 | 0 | PRICED |
| **total** | **5.19 / 4.83** | **-2.45 (-5.25 .. -0.43)** | **-3.58 (-6.85 .. -1.20)** | |

- **Absolute bound.** Removed at the inventor's maxima, V4's whole in-loop sequence free and the replay at the
  inventor's 2.0 floor give **10.05 x1 and 10.40 held out**, both below the 10.58 bar.
- **Branch detail.**
  - x1, shipped against V4 totals: gshare-14 56,971 -> 44,546; gshare-16 54,950 -> 44,741; TAGE-lite 59,533 ->
    44,227. That is 0.147 / 0.121 / 0.181 a step net, against gross forwarding misses of 0.188 / 0.162 / 0.185.
  - Held out: net 0.119 / 0.093 / 0.147 against gross 0.170 / 0.136 / 0.158.
  - History interference adds misses on the step-type branches lt and eq: under gshare-14, 17,806 -> 19,069 and
    16,711 -> 18,231. The jn/jm misses move into the replay (1,438 / 1,322 -> 1,459 / 1,424); they are not removed.
- **Break-even.** With the other central terms fixed, V4 breaks even only at a net forwarding-miss rate of about
  **0.42 a step** on the i9 (0.23 at the optimistic end of every other term). The models give 0.12-0.18. Clearing the
  bar would need more than 1.3 a step, nearly every forwarding branch mispredicted.
- **Locality model.** It has no prefetcher, no other data of the block in cache, and LRU instead of the i9's
  replacement. Its deltas are screening numbers. Running assign_bottom before the replay removes part of the
  seal-walk loss (assign_bottom never reads the tape). The seal's own side-0 walk still meets the evicted arena.

## 5. Novelty, duplicate, plausibility

- **Recombination: true.** V4 is loop fission of the shipped BM8 join, with the same join code replayed in creation
  order after the loop. It adds the known branch-free empty-word select (L192 I3, L225 BM7-BM10, PES-W step 4).
  JoinLog is the interface of the fission: it holds exactly the operand pairs the shipped join consumes. Its type
  registration in `../types.md` stands as a name. The new fact (BM8 reads tape bytes only as join sources and
  FLAT_ESC prefixes) is true, but it is the precondition of any deferral (#3823 P/H, the inventor's V1-V3), not a
  reason a deferral is cheaper.
- **duplicate_of: none.** Pool b1 and b2 are the inventor's pruned STOPs of other mechanisms (b2 is ropes).
  `../RANK.md` lists no join-log candidate.
- **Plausibility: 0.01** that a body of this shape saves the bar on x1 and held out. The absolute bound is below
  the bar on x1 under the most generous inconsistent pricing.
- **Uncertainty: 0.6.** The estimate spans about +/-2.4 ms. Its sign holds under all three predictor models and a
  +/-1 ms locality error; only the i9 forwarding-miss rate could flip it.

## 6. Refine hint and next action

- **Refine hint.** No native arm. The only lever that can flip the sign is the i9 net forwarding-miss rate at
  `out_scratch_flat.rs:2093/2095`: break-even is about 0.42 a step, against 0.12-0.18 modelled. If an
  already-scheduled stage-counter run reads it above 0.4, test the select inside PES-W's step 4 rather than as a log
  plus replay. Any post-pass must keep assign_bottom and the seal walks ahead of the arena eviction.
- **Next action (cheapest raise or kill).** `perf record -e branch-misses:pp` on those two lines inside a stage-counter
  run that is already scheduled; the i9 is the principal's to request. Below 0.4 a step the candidate stays dead.

## 7. Evidence classes

- **PROVED:**
  - the Lean word-model independence of control from word contents (Elimination.lean:162-189, Cost.lean:53-63);
  - the `T.possible` refutations JoinLog -> Induced and Induced -> JoinLog on the suite;
  - exhaustive equality on the 4,516-block small suite (in the byte model).
- **CHECKED:** byte-exact equality on 16/16 captures, 1,124 stress cases and 396 LIMIT failures; production counts
  8/8.
- **PRICED:** the ledger above, from counts times atlas prices (`branch_miss` 3.65, `rand_hop_l2_128k` 3.91,
  `rand_hop_l3_1m` 21.27, `rand_hop_mlp_open_l2/l3` 1.33/4.45, first touch 0.197 ns/B, 4.881 GHz, 4-wide).
  Instruction counts come from the assembly or the written V4 sequence. The branch and locality terms are model
  prices, not measurements.
- **UNKNOWN:**
  - the i9 per-branch forwarding rate;
  - native exactness;
  - register allocation of the V4 loop (30-37 spans it);
  - the store-port effect of two log stores a step;
  - the i9 prefetch and replacement effects on the arena eviction.

## 8. Witness

```
cd /home/user/mibz2/research/explorations/paid-inversion-climb/synth/C/scripts
python3 jlr_check.py > out/jlr_check.txt                 # 16 captures + stress, about 65 s; out/jlr_check.json
python3 jlr_check.py --small > out/jlr_check_small.txt   # exhaustive small suite, 3 s; out/jlr_check_small.json
python3 jlr_possible.py > out/jlr_possible.txt           # T.possible, 17 s
python3 jlr_cache.py > out/jlr_cache.txt                 # LRU locality model, 9 s; out/jlr_cache.json
python3 jlr_price.py > out/jlr_price.txt                 # ledger; reads the json files above and the inventor's out/rope_price.json
```

Key outputs:

- `jlr_check.txt`:
  - per block, for example `x1-b1: steps 11215 joins 7334 (inline 6529 cold 805) exact ok replay True prod {}`
    (16/16 ok);
  - `[x1] steps 84488 joins 50676 inline 45694 cold 4982 cold_bytes 563716 put_bytes 948218 empty 33812`;
  - `hazards ... K=1 580 (0.011) ... K=8 1422 (0.028)`;
  - `gshare14: shipped 56971 (0.674/step; fwd 15871 = 0.188/step) | v4 44546 | net removed 12425 (0.147/step)`;
  - `tage_lite: shipped 59533 ... fwd 15604 = 0.185/step | v4 44227 | net removed 15306 (0.181/step)`;
  - `[dev] ... empty 51122`, `tage_lite ... net removed 16323 (0.147/step)`;
  - `stress: text_ok 324, rand_ok 400, esc_ok 400, esc_slow_ok_replayed 240, esc_side_reads_replayed 208,
    escaped_cases 149, failure_cases 396, mismatches []`. A rerun of the current script was diffed against the
    first run and is identical.
- `jlr_check_small.txt`: `blocks 4516, no_strips 601, ok 7830, with_self_steps 1859, joins 4208, mismatches []`.
- `jlr_possible.txt`: `Arena->JoinLog True; Arena+JoinLog->Induced True; JoinLog->Induced False;
  Induced->JoinLog False`.
- `jlr_cache.txt`:
  - x1: `chain1.l2 29314->25513, chain1.miss 728->646, chain3.miss 3069->5559`; loop gain 0.09-0.39, seal loss
    0.21-1.21;
  - held out: `chain3.miss 3587->8654`; loss 0.38-2.20.
- `jlr_price.txt`:
  - `shipped section 32.79 instr/step`;
  - `CEILING 5.19 ... absolute bound 10.05`, `ESTIMATE -2.45 ms (range -5.25 .. -0.43)`;
  - held out `28.71`, `CEILING 4.83 ... absolute bound 10.40`, `ESTIMATE -3.58 ms (range -6.85 .. -1.20)`.
- Inventor rerun, redirected to the scratchpad:
  `python3 -c "import sys; from pathlib import Path; sys.path.insert(0,'.'); import rope_elim as R; R.HERE=Path(S); R.main()"`,
  then the same for `rope_price`. The V4 entries are identical to the committed `out/rope_price.json` (ceiling
  8.068 / 8.352, estimate 0.812 / 0.548).
