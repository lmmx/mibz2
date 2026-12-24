# C / b-seed-dyn-rope-elim-fused-sealwire: rope-deferred word joins in elimination, three placements

Inventor worker (internal) of `explore--paid-inversion-climb`, seed pick `seed-dyn-rope-elim-fused-sealwire`
(source `../W00/seed-seed-dynamics.md` picks 1-3; root Arena+ThinQ->Links, suggested prior grammar-slp).
Build-free: Python 3 + numpy on the shared captures only. Pins: decoder origin/master `10ffe9de12b6`
(`/home/user/scratch/pic/base/src`, identical `out_scratch_flat.rs` in `/home/user/scratch/pic/arms/base`,
which built the callgrind runs), captures per `../../captures/MANIFEST.json`.

**Status: COMPLETE.** Verdict: **STOP** for rope-deferred joins in all three placements (every rope body's
floor-charged ceiling is at most 5.49 ms x1, and at most 9.11 ms for any deferral design even with the
forwarding branches removed; the bar is 10.58). The family's one residue is **V4, a branch-free join log
replayed into the unchanged flat tape**: ceiling 8.07 ms x1 (8.35 held out), estimate +0.8. It is
**marginal**, below the bar, and kept for composition.

Units: x1 CPU ms over the 233 Open blocks at 10 workers, route 10t_direct, release 0.5.35. Evidence
classes: PROVED, PRICED, UNKNOWN (section 7). No body here has a wall time. The local one-CPU proxy ms
quoted from #3823 are measured wall times of other harness arms and are kept separate.

## 0. Pick and placements

The seed proposes that elimination joins write 8 B rope nodes (left, right) instead of tape copies
(x1: 1,647,746 puts, 32.9 MB of tape, 2.75x the final band-word bytes) and that seal materialises only the
final band words. Its three placements and seed prices:

| placement | budget | replaces (stale stage ms) | seed lb / est |
|---|---:|---|---|
| (1) Arena+ThinQ->Links: rope elimination + fused seal+wire | 46.16 | eliminate+seal+wire 56.744 | 25.60 / 45.66 |
| (2) Strips->Bands: arena + elim_rope + seal_materialize | 42.67 | arena+eliminate+seal 53.251 | 29.73 / 47.31 |
| (3) Arena->Bands: elim_rope + seal_materialize | 32.85 | eliminate+seal 43.432 | 19.91 / 37.49 |

Kill first: a Python replay of the elimination with ropes on the captures. Prune if expansion visits
exceed puts or if the join share is under 30%. **Both prune conditions hold** (section 3). The seed's
`elim_rope` lb of 12.01 ms against the 32.666 ms stage assumes that the joins are most of elimination. On
the shipped BM8 kernel the copying is 17.8-22.9% of elimination's instructions. The step (link updates on a
CHAIN-bound address chain, step-type mispredicts) and the empty-word forwarding tests make up the rest,
and ropes touch none of it.

## 1. Prior records that bind

- **#3823 flat-pair-price** (`research/composition-probes/flat-pair-price/README.md:28-73`), local one-CPU
  wall for one copy of the Open blocks, D/J layouts, measured through seal: D1 (BM8 copies) 79.161 / 80.415 ms;
  **N1_hybrid32_dag** (lazy DAG when either operand exceeds 32 B, which is this file's `ops<=32` structure)
  84.596 / 85.189 (+5.4 / +4.8 ms against D1), "N1 expands 59,441 roots and 411,224 leaves";
  **N2_hybrid16_dag** 90.670 / 93.049 (+11.5 / +12.6), 91,008 roots and 761,473 leaves; P17/P33/P65 and
  H17/H33/H65 (8-byte `[wx, wy]` descriptors for joins of combined length >= cutoff) all cost more than
  their controls, and H33/D1 is 1.0189 / 1.0634.
- **seal-reference-census** (`research/composition-probes/seal-reference-census/README.md`): STOP. Only 1,139
  of 106,866 long-band lookups repeat a reference (1.07%, 35,484 of 10,244,526 bytes). Hash-consing all
  1,647,746 joins costs 26.36 CPU ms x4.
- **L15** (`map/stops-a.md:543`): SLP expansion into `out` via `copy_within` (memoised back-copies) is
  1.077-1.080x slower than a flat L2 spelling, and DFS expansion 1.556-1.562x. **L16** (`:306`): `join()` was
  50.3-51.3% of the old harness's step; 8 B SLP rules cut steps 33.7% but cost 1.110x in A6b.
- **L225** (`map/stops-c.md:320-325`): BM7/BM9/BM10 (speculative unconditional 2x16 B or 2x32 B tape loads and
  stores on empty-word steps) KILL, bound by the store port; **BM8** (AVX2 32 B inline join, inline
  non-overlapping put_slow) is the keeper and ships: 0.8632 / 0.8953 x V6, -21.5% Bcm. Empty-word steps are
  38.26% of steps (wx==0 27.24%, wy==0 11.02%). **L224**: cmov on `aw.cmp(bw)` KILL (CHAIN).
- **D5 `atlas-fused-seal-wire`**: kernel 0.939-0.944x (`docs/journal/2026-12-20-atlas-hill-climb.md`), but
  whole decode on the i9 regressed 1.0175 D / 1.0209 J (`frontier/deltas/2026-12-21-atlas-stack-i9-readback.md`).
  It is inert on the direct route (`try_fused` requires `!rle_meta.enabled`). SealWireFused
  (`../W00/seed-seed-words.md` pick 3) is the registered fused seal+wire mechanism (sub-bar, kept for
  composition).
- **Stage prices** (`map/prices.md:53-54`): eliminate 32.666 and seal 10.766 are STALE. Both predate BM8
  and V6b, which ship. Every saving below is therefore priced against the shipped BM8 join work, derived
  three ways (section 3), never against the stale stage total.

## 2. Replay of the shipped elimination with rope words

`scripts/rope_elim.py` rebuilds the arena from each capture (out_scratch_flat.rs:487-640 semantics) and runs
the BM8 elimination (`eliminate_narrow_bm8_avx2`, :2060-2180) on handles. Every nonempty join is recorded
as a rope node (left, right) and as its flat tape word. The seal's band split follows :706-870.
It checks:

- **production equality**: on all 8 x1 blocks, all 11 fields (init_nodes, final_nodes, steps, puts,
  put_bytes, self_close, bot_wins, top_wins, equal, bands, bands_long) equal
  `research/cost-map/results/block-costs.tsv`. The 233-block sums of that table are steps 2,668,970,
  puts 1,647,746, put_bytes 32,908,218, bands 827,858, long bands 106,866 and self_close 0;
- **exactness, 16/16 captures**: rope expansion equals the flat tape word for every final node. The
  width-weighted multiset of band words (node word ++ thin byte) equals the captures' independent return
  words (walk-derived `B.wlen`/`B.off`), and the mass equals n;
- **every join is reachable** from some final band word (0 unreferenced joins, 16/16). The longest join is
  1,606 B and there are no `FLAT_ESC` (>= 8191 B) words on any capture.

Pooled counts (8 x1 captures; dev = the 8 held-out captures):

| | steps | joins (inline / cold) | put bytes | bands | band-word bytes | empty-word steps |
|---|---:|---:|---:|---:|---:|---:|
| x1 | 84,488 | 50,676 (45,694 / 4,982) | 948,218 | 27,235 | 344,231 (2.75x amplification) | 40.0% |
| dev | 110,758 | 59,636 (55,568 / 4,068) | 905,840 | 41,440 | 360,945 (2.51x) | 46.2% |

x1 scale factors to the 233 blocks: joins 32.52, bands 30.40, steps 31.59. The held-out regime is scaled by
233/8 blocks.

Rope expansion counts (x1 pooled; per-band expansion re-walks every root path):

| rule (flat below the cut) | rope nodes | visits, all bands | leaves | rope-root bands |
|---|---:|---:|---:|---:|
| pure rope | 50,676 (100%) | 672,117 (13.3x joins) | 341,182 | 10,247 |
| ops<=16 (N2 structure) | 8,645 (17.1%) | 48,573 | 29,410 | 3,059 |
| ops<=32 (N1 structure) | 4,982 (9.8% = exactly the cold joins) | 30,319 | 20,283 | 1,953 |
| ops<=64 | 2,295 (4.5%) | 17,393 | 13,820 | 1,044 |

Cross-check against #3823: ops<=32 rope-root bands scale to 59,365 x1, against N1's measured 59,441 roots
(0.1%).

**Memoised seal** (`memo_seal`: every join a rope node, the seal materialises each band word once in seal
order and memoises every expanded node, so a later reference copies it contiguously): x1 pooled visits
50,676 (exactly one per join), child events 34,616 atom writes, 25,308 memo copies (300,181 B, 92.7% of
them at most 32 B) and 41,428 recursions; 9,248 root expansions, 999 root copies, 3,049 root atoms, 13,939
literal bands; maximum depth 26. A gshare simulation (14-bit history, 16,384 2-bit counters, the family of
callgrind's predictor) of the child-type branches (atom? memoised?) mispredicts **0.93 per join** (x1),
0.95 (dev).

**Branch stream of the elimination** (forwarding tests, inline test, step-type tests in program order),
simulated: forwarding mispredicts per step are gshare-14 0.192, gshare-18/24-bit history 0.225, a
context-majority oracle on 12 / 20 history bits 0.161 / 0.112 (dev 0.170 / 0.209 / 0.139 / 0.092).
Callgrind on the real binary attributes 0.367 / 0.407 / 0.392 mispredicts per step to the two forwarding
lines of b1 / b51 / b379. Its Bc equals steps on line 2093 and wx!=0 steps on line 2095, so the forwarding
is two branches, as modelled. Callgrind's rates (wx==0: 26.8 / 26.7 / 25.6%; wy==0 given wx!=0:
13.2 / 20.0 / 19.1%) sit at the minority-outcome rates of the replay (25.2 / 30.1 / 29.0% and
12.5 / 20.5 / 19.3%), which is bimodal behaviour. The real global history is noisier than the modelled
stream, and the i9's rate on these two branches lies somewhere in this range (UNKNOWN).

## 3. The shipped join work (BM8) and the kill-first criteria

Per-line callgrind attribution of `eliminate_narrow_bm8_avx2` on x1-b1 / b51 / b379
(`/home/user/scratch/pic/calib/cg-b{1,51,379}.out`, re-extracted by `rope_price.py` with
`callgrind_annotate` and asserted equal to the recorded values). COPY = lines 2101, 2102, 2108 and 2110,
plus `put_cold_bm8` inclusive and 4 Ir per inline join for the inlined AVX2 loads and stores. FWD = lines
2093 and 2095:

| block | copy Ir share | copy Bcm share | forwarding Ir share | forwarding Bcm share | forwarding Bcm/step |
|---|---:|---:|---:|---:|---:|
| b1 | 0.229 | 0.111 | 0.074 | 0.424 | 0.367 |
| b51 | 0.186 | 0.058 | 0.080 | 0.456 | 0.407 |
| b379 | 0.178 | 0.058 | 0.081 | 0.451 | 0.392 |

Copy-only BM8 join work, x1 (PRICED; callgrind used as a work ratio only):

- (a) callgrind share of the stale stage: 0.198 x (32.666 - 7.77 mispredict time) + 0.076 x 7.77 = **5.51 ms**.
  The mispredict time 7.77 = 2,668,970 steps x 1.2112 i9 induction misses/step x 0.658 elimination share x
  3.65 ns. The i9/callgrind transfer is 0.910;
- (b) kernel bench (#3733): BM8 = 0.8632 / 0.8953 x V6 7.026 ns/step; minus V6's step part 4.15 ns (1t)
  gives 1.92-2.14 ns/step of join, scaled to 10t (6.19/5.7) and to production (stage 12.2392 ns/step over
  bench A 9.617 x 1.086): **6.50-7.27 ms**;
- (c) pre-BM8 atlas put work (1,485,755 x 5.55 + 161,991 x 13.8 + 32,908,218 B x 0.095 = 13.61 ms) times
  BM8/bench-A join ns per step (1.92-2.14 / 3.914): **6.66-7.44 ms**.

**G_copy = 7.44 ms x1** (the maximum), 7.18 ms held out. The forwarding mispredicts are separate:
**F_fwd = 1.09 / 1.87 / 3.45 ms x1** (oracle-h20 / gshare-14 on the modelled stream / callgrind x transfer)
and 1.09 / 2.00 / 4.17 held out.

Kill-first criteria: (i) **expansion visits exceed puts**: pure rope 13.3x joins on x1 captures (12.4x
scaled to the 233 blocks; 11.6x held out; per block 9.2-26.0x), so non-memoised ropes are pruned. Memoised
ropes visit exactly once per join but pay 2 child decisions per join at 0.93 mispredicts. (ii) **join share
under 30%**: copy work is 17.8-22.9% of elimination Ir and 16.9-22.8% of the stale stage time by
(a)-(c), so it is pruned. Counting the forwarding tests as join work gives 25.9-30.3% of Ir and 51-54% of
mispredicts, but ropes do not remove the forwarding decision (a rope node is still written only for a
nonempty join).

## 4. Bodies

All costs are x1 (233 blocks), from `scripts/out/rope_price.txt`. Floors: one store-port cycle 0.205 ns
(4.881 GHz, `map/prices.md:65`), one extra uop 0.051 ns, `rand_hop_mlp_open_l1` 0.67, `rand_hop_l1_32k`
1.024, `word_copy_le32_avx2` 0.72, `word_copy_le64_avx2` 1.02, `word_copy_chunk32_byte` 0.017,
`branch_miss` 3.65. Seal credit: the shipped seal's long-band copies from the tape are no longer done there:
long-band bytes x 0.017 + long bands x 0.72 = **0.24**.

### V1 pure rope, per-band DFS at seal (placements 2/3; placement 1 inside the fused loop)

`elim_rope: Arena -> InducedRope` (an 8 B node per join), `seal_dfs: InducedRope x ThinQ -> Bands`.
Floor added: node stores 1.65M x 0.205 = 0.34, internal visits 10.06M x 0.67 = 6.74, leaf writes
10.37M x 0.205 = 2.13, total 9.20. **Ceiling 7.44 - 9.20 + 0.24 = -1.52**, estimate -34.7 (visits at
1.024 plus 0.25 mispredicts each). Held out: -1.65 / -34.5. Dead at the floor.

### V2 hybrid ropes (flat when both operands <= K; K=32 is N1, K=16 is N2)

Removed: the rope joins' share of G_copy (K=16 / 32 / 64: 2.78 / 2.21 / 1.25). Floor added: node stores,
internal visits and leaf writes of rope-root bands (0.59 / 0.31 / 0.12). **Ceilings 2.19 / 1.89 / 1.13**,
held out 1.68 / 1.34 / 0.75. Measured: N1 +5.4 / +4.8 and N2 +11.5 / +12.6 local ms against D1 (#3823).
Dead.

### V3 memoised seal: the strongest rope body (all placements)

- **Signature**: `elim_rope: Arena -> RopeArena` (8 B node (wx, wy) per nonempty join, the handle keeps
  `(len<<19)|index`), `seal_memo: RopeArena x ThinQ -> Bands (+ spelling)`. For placement (1) the seal is
  instead `fused_seal_wire_memo: RopeArena x ThinQ -> Links`.
- **Replaces**: the copy part of eliminate (inline 32 B joins, put_cold_bm8, 32.9 MB tape writes), and the
  seal's tape-to-spelling long-word copy.
- **Exactness**: expansion is a monoid homomorphism that commutes with the step:
  `research/lean-bwt/LeanBwt/NestedRef.lean:51` (`expandRef_append`), `:329` (`refWordIET_step_expand`),
  `Elimination.lean:935` (`step_represents`). Memo copies are exact because a node is memoised only after
  its expansion completes (the DAG is acyclic). Checked exhaustively on 16/16 captures.
- **Counts, x1**: 1,647,746 node writes, 1,647,746 visits, 2.17M memo checks, 1.13M atom writes, 0.86M
  copies, 1.53M mispredicts (gshare-14).
- **Charged cost (floor)**: node stores 0.34 + visits at the MLP floor 1.10 + memo stores 0.34 + atom writes
  0.23 + copies 0.18 = **2.19**. **Ceiling 7.44 - 2.19 + 0.24 = 5.49** (held out 5.07).
- **Realistic**: node writes 2 stores 0.68, dependent visits 1.69, memo checks 1.11, memo stores 0.34,
  atoms 0.23, copies 0.62, frames 0.68, giving 5.34 before mispredicts; mispredicts 1.53M x 3.65 = 5.57.
  **Estimate -3.24** (with half the simulated mispredicts -0.45; held out -4.29 / -1.27).
- **Bookkeeping** (state that keeps it exact): node array, 8 B a join (about 57 KB a block); a memo
  location per node, 4 B a join; the spelling or inline16 slot that holds each memoised expansion; the
  long-hash dedup still needs the band bytes, so it runs after materialisation. A dedup hit leaves its
  bytes in the spelling (memo pointers into them stay valid), which costs footprint, not correctness.
- **V3 with branch-free node logging** (V4's select applied to the node write): ceiling 5.49 + 3.45 - 0.48
  = **8.46**, estimate +0.46 (held out 8.60 / -0.55). The forwarding part belongs to V4, which does the
  same without ropes.

### Placements

All three placements share V3's rope-attributable saving. (2) Strips->Bands keeps the arena unchanged
(9.819). (3) Arena->Bands is the same body without the arena. (1) Arena+ThinQ->Links runs the memoised
expansion inside the fused seal+wire band loop. The band word still has to be materialised there, so the
rope gains nothing from the fusion. The fusion's own saving is SealWireFused's (registered, sub-bar), and
its native analogue D5 regressed whole decode by 1.75-2.09% on the i9. Placement (1) is therefore
V3 + SealWireFused, a **recombination**, and its rope part is realistic-negative.

### V4 branch-free join log, replayed into the unchanged tape (the residue; candidate 2)

- **Signature**: `elim_log: Arena -> Arena' x JoinLog x (stop, failed)`, `replay: JoinLog -> Tape`; the
  seal is unchanged (`Tape x Arena' x ThinQ -> Bands`). It is placed inside placements (2) and (3), and
  only eliminate changes.
- **Mechanism**: in `eliminate_narrow_bm8_avx2`, replace the forwarding branches and the in-loop copy
  (:2093-2113) by `sel = (wx != 0) & (wy != 0)`, `h = ((m+n) << 19) | stop`, `word = sel ? h : (wx | wy)` (when
  `!sel` one operand is 0, so `wx | wy` is the forwarded word, or 0 when both are empty).
  `log[cnt] = (wx, wy)` is an unconditional 8 B store, with `cnt += sel`, `stop += sel * (m+n)` and
  `failed |= stop > limit`. After the loop, replay `log[0..cnt)` in creation order with the shipped inline
  and cold join code at the recomputed `stop`. A join reaching `FLAT_ESC` takes a predictable rare branch
  that writes its total to a side table, which escaped operands read instead of the tape prefix (0 such
  events on 16/16 captures).
- **New fact**: the BM8 elimination reads tape bytes only as join sources (:2103-2104, put_cold_bm8 copies)
  and `FLAT_ESC` length prefixes (:2697, :2705), so every tape write commutes out of the CHAIN-bound loop.
  The forwarding decision is off the address chain (`word` feeds only `set_word` and the next `wx`/`wy`),
  so a select there does not lengthen the chain, unlike L224's cmov on `aw.cmp(bw)`.
- **Exactness**: the replay writes the same bytes at the same offsets in the same order, and no reader
  sits between creation and replay. The arena (widths, links, word handles) is identical because handles
  are computed from (stop, m, n) as at :2099-2108. In the model this is the creation-order identity checked
  on 16/16 captures. In the shipped kernel it rests on code reading, so it is UNKNOWN until a native
  differential test.
- **Counts, x1**: 2,668,970 log stores (one a step), 1,647,746 replayed joins (90.2% inline, 9.8% cold, cold
  bytes 59% of 32.9 MB). Log footprint 8 B a join, about 57 KB a block, L2-resident.
- **Charged cost (floor)**: removed G_copy 7.44 + F_fwd 3.45. Added: replay 1.65M x (2 stores + 3 loads + 6
  uops) + cold bytes x 0.017 = 2.00, and in-loop log 2.67M x (store + 2 uops) = 0.82. **Ceiling 8.07** (held
  out 8.35).
- **Realistic**: removed 0.5 x G_copy (the copies run partly in the shadow of the latency-bound chain;
  range 0.3-0.7) + F_fwd 1.87 (gshare-14), minus the replay 3.69 (2 x 0.72 + 0.5 per inline join, 2 x 1.02
  + 1 per cold join, plus bytes) and the log 1.09. **Estimate +0.81**, range -2.55 to +3.88 (held out +0.55,
  -3.12 to +4.15).
- **Bookkeeping**: log array, cnt, stop, failed and the `FLAT_ESC` side table. The unconditional log store
  on the 40% empty steps writes the slot that the next real join overwrites (no extra footprint, one store
  each, charged). L225's binding was 2 wide stores and 2 loads per empty step, and V4 adds one narrow
  store; the in-loop stores per step fall by 0.23 (2 x 0.617 joins/step removed, 1 added).
- **Novelty**: new-representation. The tape is held as a `JoinLog` of handle pairs during elimination and
  materialised after it. This differs from #3823 P/H (8 B descriptors only for joins of >= 17/33/65 B, kept
  as descriptors into seal, branchy) and from BM7/BM9/BM10 (unconditional in-loop tape copies).
- **Uncertainty**: the i9 rate of the two forwarding branches (0.11-0.39 per step spans 1.1-3.45 ms), the
  marginal in-loop cost of the copies inside the CHAIN-bound loop, and store-forwarding effects of the
  select. Plausibility of a positive native result: 0.25. Plausibility of clearing the bar: 0.
- **Composition hook**: V4 removes about 20% of elimination's instructions from the dependent loop, which
  is the headroom the two-block AMAC induction needs (`vocab/prices.md:115` caps that interleaving at
  13.3 ms, about 1.7 expected). It is UNKNOWN and unpriced here.

## 5. The bound that kills the target (STOP)

Any body that defers elimination joins saves at most G_copy + F_fwd - puts x f. This covers ropes of any
cut, memoised or not, materialised from strips, from the arena, or inside a fused seal+wire loop. The
terms are:

- G_copy <= 7.44 ms is the BM8 copy-only join work, the maximum of three derivations (each generous: the
  stale pre-BM8 stage, Ir share taken as time share, kernel ratios carried to production);
- F_fwd <= 3.45 ms is the forwarding mispredicts. They are removable only by branch-free logging, which
  needs no ropes (V4);
- f >= 1.08 ns is the per-join floor of any deferral: an 8 B node store 0.205, one expansion visit at the
  L1 MLP floor 0.67 and one memo or copy store 0.205. Every join is reachable from a final band word (0
  unreferenced joins, 16/16 captures), so none can be skipped, and materialising a join without visiting it
  is impossible.

The result is **at most 9.11 ms x1 (9.47 held out), below the 10.58 bar**. Clearing the bar would need
f < 0.19 ns per join x1 (0.44 held out), less than one store. Without forwarding credit, even a free rope
saves at most 7.44. Non-memoised designs are killed independently: at the generous pre-BM8 atlas put prices
(13.61 ms of put work), the relaxed optimum over every rope/flat split with leaf costs dropped is
Sum_v max(0, g(v) - 0.205 - 0.67 x paths(v)) <= 10.11 ms x1 (9.91 held out). Each join lies on 6.53 root
paths on average.

Sensitivity: the any-deferral bound reaches the bar only if the shipped copy work exceeds 8.91 ms with
forwarding credited, or 12.36 ms for ropes alone. That is 20% (66%) above the highest of the three
derivations. Only the pre-BM8 put prices (13.61 ms) are that high, and BM8 replaced the put they
measured. Even at 13.61 the best rope body's estimate is +2.9 (V3: 13.61 - 10.91 + 0.24), far below the bar.

## 6. Candidates returned

| key | verdict | ceiling x1 | est x1 | held out (ceiling / est) | binding |
|---|---|---:|---:|---|---|
| rope-deferred-joins (V1-V3, placements 1-3) | STOP | 5.49 (best body V3); 9.11 for any deferral | -3.24 (V3) | 5.07 / -4.29; any deferral <= 9.47 | the BM8 join work is 7.44; every join reachable; memoised expansion costs 0.93 mispredicts a join |
| join-log-replay (V4) | marginal, kept for composition | 8.07 | +0.81 | 8.35 / +0.55 | ceiling below the bar; i9 forwarding rate UNKNOWN |

**Witness** (both): `cd /home/user/mibz2/research/explorations/paid-inversion-climb/synth/C/scripts &&
python3 rope_elim.py > out/rope_elim.txt && python3 rope_price.py > out/rope_price.txt` (about 5 s). The
inputs are the 16 captures (`captures/load.py`), `research/cost-map/results/block-costs.tsv`,
`captures/calib/callgrind-rows.json`, `/home/user/scratch/pic/calib/cg-b{1,51,379}.out` with
`callgrind_annotate` on `out_scratch_flat.rs` at pin 10ffe9de12b6, and the atlas through `synth/tools.py`.
Key outputs: production exact 8/8; exactness True/True/True on 16/16; unreferenced joins 0; pure visits
672,117 against 50,676 joins; memo_seal visit 50,676 and mispredicts 46,970; G_copy 5.51 / 6.50-7.27 /
6.66-7.44; F_fwd 1.09 / 1.87 / 3.45; bound any_rope_le 9.11; V4 ceiling 8.068, est 0.812.

**Next actions.** STOP: none. Reopening it needs evidence that the shipped BM8 copy work exceeds
8.91 ms x1 (12.36 ms for ropes without branch-free logging), against 5.51-7.44 derived here. Such evidence
would be a native ablation of the in-loop copies, and none is planned. V4: the cheapest raise or kill
is a per-branch readback of the two forwarding branches on the i9 (`perf record -e
branch-misses:pp`, lines 2093/2095 of `eliminate_narrow_bm8_avx2`) inside an already-scheduled
stage-counter run. Below 0.15 mispredicts a step, V4's estimate is negative and it dies. Above 0.3, the
next step is a native kernel arm of V4 in the hill-climb harness against D1/BM8, with an exact tape
differential. Neither step is taken here: the i9 is the principal's to request.

## 7. Evidence classes

- **PROVED**: the model replay equals production on 11 fields for 8/8 x1 blocks; rope expansion equals the
  flat word, band words equal the return words and mass equals n on 16/16; 0 unreferenced joins; no
  `FLAT_ESC` word; the memoised seal expands each join exactly once (16/16). Rope exactness in law:
  NestedRef.lean:51, :329, :299, Elimination.lean:935.
- **PRICED**: G_copy (three derivations), F_fwd (three predictor models), V1-V4 floors, ceilings and
  estimates, and the any-deferral bound (counts x atlas prices, written in `rope_price.py`). The bound is a
  lower bound on cost only in its f term: each of the three per-join costs is unavoidable for a deferred
  join.
- **UNKNOWN**: the i9 per-branch mispredict rates (forwarding; memo child-type), the marginal in-loop cost of
  BM8's copies on the CHAIN-bound loop, V4's store-forwarding behaviour, and V4's native exactness (model
  plus code reading only).

## 8. Types

`JoinLog` registered in `../types.md`. `InducedRope` (already registered by seed-dynamics) is the rope
artefact of V1-V3.
