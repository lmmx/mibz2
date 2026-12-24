# INV1 mtf: inverse MTF/RLE2, `Syms -> Runs` (budget 21.96 x1 ms; stage 32.537)

Inventor for cell `mtf` of `explore--paid-inversion-climb` (wave INV1). Build-free: Python 3 + numpy on
the shared captures, plus llvm-mca as a static screen on hand-written assembly. No compile, no corpus
rebuild. **Status: complete. Verdict: STOP for the cell** (C1). There is one marginal composition
leftover (C2).

Evidence classes are kept apart throughout:

- PROVED means an exhaustive check.
- PRICED means counts times measured prices.
- UNKNOWN is everything else.

No body here has a wall time. Search effort is not reported as decoder CPU.

## 0. Cell, budget, holds

- **Hole.** In T.HOLES (direct route) the hole is `Syms -> Runs`. It is possible, with budget_direct 21.96 x1 ms (0.97 ns a symbol,
  1.345 ns a run). The stage is 32.537 x1 ms = 16,320,934 runs x 1.99 ns (`mtf_run` atlas 1.88 ns 10t).
  A body clears the 10.58 ms bar only if it costs under 21.96 ms, which means removing 32.5% of the stage.
- **Live hold.** #3940 front-ranks (program-retained-ranks, head 3e28f5db) owns `MTF -> Pass 1`. A candidate
  that touches Pass 1, run records or `ret_start` is priced on master and on 3e28f5db, and builds no second
  producer of those. On 3e28f5db, `src/runs/ranks.rs` keeps the same bitmaps, the same MTF move and the same walk.
  It replaces the 2-byte records and the count RMW with a direct rank-queue write. The in-cell work priced below
  (symbol load, move, walk, rare paths) is therefore identical on both pins. The output work is held on both.

## 1. STOPs that bind this cell (from map/stops-a, -b, -c §2; binding cost)

| record | mechanism | binding cost |
|---|---|---|
| L196 mtf-dense-ranks-wikidata | move-free oracle (byte precomputed, one load) | front 41.8 -> 28.5 ms on a one-shuffle-port VM: **the whole move is 31.8% of the front = 10.35 ms x1, below the bar even free** |
| hot-loop journal 2026-12-19 (Golden Cove) | deletion oracles | no counts 0.942, no records 0.958, neither 0.839. No move+records+counts 0.652. Front Pass 1 alone 0.086 |
| L252 Huffman->MTF handoff | free (rank, run) pairs | S4 1.7 ms of 256.95 wall = 4.4 ms x1. The producer costs more (wider entries 2.7-3.1 ms 1T; 97% of runs carry state across lookups) |
| L258 flush-bitmap handoff | front Pass 1 removed | Huffman + front-ranks 0.9923 / 1.0065 against bar 0.970; the flush adds 1.4-1.8 ms to Huffman |
| L58 / L62 runs-front-and-fill | 1-vpshufb s<17 head, u16 records, YMM_STEPS | s<17 branch +10..18% (15-17.5% mispredicts); u16 store +6..9%. YMM_STEPS (d5e95794) -3.9..-4.5% on an Intel VM, lost on Zen 3, **untested on the i9** |
| L73 two-tier LUT16 | s<17 head + second tier | +10.62 ms: 13.65% of literals are 17..32 |
| L109, compound-mtf R2/R3 | two symbolic chains, equivariant MTF | front is throughput / port-5 / instruction bound, not latency bound; interleave gives nothing |
| compound-mtf V1_step16, PAIR16, TRIPLE8; pair32-collective (PAIR32) | multi-literal tables | 1.28-2.12x; Bcm x3.4-5.6; PAIR32 31.7 KiB table D1 misses, 1.07-1.10x |
| #3930 gated multi-literal MTF | gated pair step | 1.0117x / 1.0312x |
| mtf-permutation-chunks | chunked permutation products | exact, loses |
| L3 dated MTF / L31 Column front / L34 two-level register list / L46 non-Open | alternative list representations | layout and chain costs; zero Open entries for L3 |
| L182 | RLE2 in the Huffman LUT, PAIR32 32B-XOR | STOP |
| L199-203 V1/V1f, V2, V3/V3b, V4, V5 | indexed addressing, cold path, 3-shuffle, counts post-pass, position expansion | V4 1.10-1.17, V5 1.25-1.34. **V1f (un-lamination) and V3 untested on the i9** |
| L2, L59 mtf-fold | L1 batch | codegen hazards, late refusal |
| (excluded) | cross-block reuse at x4 | benchmark artefact: x4 is four copies of x1; zero on held-out data |

## 2. Counts on the captures, and the i9 per-literal decomposition

### 2.1 Census

`mtf_census.py` decodes every capture exactly as `front_avx2_u8` does and asserts that the decoded L equals B.L. All 16 blocks pass, in 0.7 s.

| | x1 (8 blocks, 686,039 literals) | dev (969,672 literals) |
|---|--:|--:|
| symbols / literal, records / literal, rows / literal | 1.4971, 1.0585, 10.495 | -, -, 7.425 |
| rank 1 / <8 / <16 / <32 | 0.1335 / 0.5095 / 0.8512 / 0.9858 | 0.1703 / 0.5331 / 0.8315 / 0.9835 |
| far moves (rank >= 32 path) | 0.0142 | 0.0165 |
| word crossings | 0.0234 | 0.0239 |
| long runs (>127) | 0.0082 | 0.0052 |
| run total == 1 | 0.7687 | 0.7024 |
| class switches (rank-16 class / rank-8 class) | 0.22 / 0.4355 | |
| age <= 2 / 8 / 32 / 256 literals | 0.1335 / 0.4294 / 0.8196 / 0.9812 | |

The rank histogram is flat at about 4-6% each over ranks 1..15, which reflects hex identifier regions.

### 2.2 i9 PMU decomposition

Source: `mtf_rle2` in `research/cost-map/results/i9-stage-counters.json` (v0.5.33, Wikidata x4, 1724 blocks, all roles), divided by 4 x 15,147,621 literals.

| build, mode | cycles / lit | instructions / lit | retired slots / lit | mispredicts / lit | TMA retiring / bad spec / back end / front end |
|---|--:|--:|--:|--:|---|
| default 10t_direct | 10.556 | 28.28 | 31.62 | 0.0717 | 74.9 / 11.0 / 11.1 / 3.0 % |
| default 1t | 9.599 | 28.04 | 30.84 | 0.0715 | 80.3 / 12.2 / 5.1 / 2.4 % |
| jcc32 10t_direct | 10.389 | 28.30 | 30.99 | 0.0719 | 74.6 / 11.6 / 10.8 / 3.0 % |

- **Calibration.** The stage table gives 32.537 ms x1 = 10.556 cycles a literal, so 3.082 ms x1 is one cycle a literal. One fused-domain slot a literal at the 4-wide bound costs **0.771 ms x1**. The VM move-free oracle gives a cross-check: 10.35 ms for 14 removed move slots is 0.739 ms a slot.
- **Split by TMA class (ms x1).** Retiring 24.36, bad speculation 3.58, back end 3.61, front end 0.98.

### 2.3 Hot-path slots

The hot path (`hot-loop-chain-mtf-front/results/mca/hot-A.s`, 25 instructions) is counted in Skylake fused-domain slots.

| class | slots |
|---|--:|
| symbol | 1 |
| move | 14 |
| walk | 8 |
| output (held) | 6 |
| **total** | **29** |

The 14 move slots are:

- cmp/jae far: 1
- shl: 1
- 4 indexed vpshufb load-ops, un-laminated: 8
- 2 vpor: 2
- vmovd and movzx: 2

The 6 held output slots are 2 byte stores, the cursor add and the indexed count RMW (3).

- **Un-lamination on the i9 (PRICED inference from the PMU).** The measured 31.62 retired slots minus the 29-slot hot path leaves 2.62 slots a literal for rare paths and bitmaps. That fits the 3.28 extra instructions a literal. Without un-lamination the hot path would be 24 slots, and the rare paths would need 7.62 slots a literal, which these counts cannot supply.

## 3. Candidates

### C1 `mtf-stop-slot-floor`: STOP for `Syms -> Runs` (bound, no body)

- **Signature.** `Syms -> Runs` (root_sig `Syms->Runs`). It would replace the shipped mtf stage (32.537 x1 ms) on master and
  on 3e28f5db.
- **Mechanism of the bound.**
  - The stage is issue-bound on the i9: retiring 74.9%, IPC 2.68, back end 11%.
  - The loop-carried chains are short: the list chain is vpshufb + vpor = 2 cycles, and the bit-walk chain is blsr = 1 cycle. Both are far below the 10.56 cycles a literal.
  - So any exact body saves at most 0.771 ms x1 for each fused slot a literal it removes, plus whatever mispredicts it removes net of their replacement cost.
- **In-cell shipped slots.** 31.62 - 6 (held output: records, cursor, counts) = 25.62.
- **In-cell floor for any exact AVX2 body** (PRICED; generous):

  | term | slots | why |
  |---|--:|---|
  | symbol load | 1 | each literal's rank must be read |
  | move | 9 | AVX2 has no byte-granular cross-lane permute (`vpermb` is AVX-512 VBMI, absent on the i9-10900K). A 32-entry byte list therefore needs at least 2 in-lane `vpshufb`, 1 cross-lane op and 1 combine, plus addressing (shl, add), the far-rank check and the extraction to a GPR. The best exact construction is the lane swap in C2, exhaustively checked. |
  | walk | 5 | tzcnt (next literal), blsr (clear), bzhi + shrx (bijective run total), fused cap check. The shipped `test`, `mov` and `jmp` are granted removable by unrolling and rotation. |
  | rare paths | 0.229 | 5 slots per far move, word crossing or long run (0.0458 events a literal); bitmaps granted free |
  | **total** | **15.23** | |

- **Mispredicts.** These are granted 0.52 ms net:
  - Making the word crossing branch-free costs at least one slot every literal (0.771 ms) to remove 1.29 ms.
  - Far moves (1.18 ms) stay: a 256-rank branch-free move does not fit in 9 slots.
  - Long runs (0.91 ms) stay: the record format is held.
- **Ceiling.** (25.62 - 15.23) x 0.771 + 0.52 = **8.53 ms x1**, which is 2.05 ms short of the 10.58 bar.
  - To reach the bar, the move would need at most **6.34 slots** a literal. Nine is the AVX2 minimum constructed. A 16-entry
    single-shuffle head with a branch (L58, L73) has already lost to mispredicts: 15% of literals have rank 16..32.
  - **The binding term is the move floor.** It is PRICED over the AVX2 constructions, not PROVED minimal.
  - Granting the move a hypothetical 3-slot floor would raise the ceiling to 13.2 ms. A single-instruction byte permute could do that, but it does not exist on the target.
- **Realistic saving.** C2 alone, 3.70-3.85 ms. Short of a move of at most 6.34 slots, nothing else in the cell can carry the gap.
- **Oracle cross-checks.** Both are unreachable as exact in-cell bodies:
  - the move-free oracle, 10.35 ms (one load and no state);
  - free (rank, run) pairs, 4.4 ms x1. The input `Syms` is fixed in this cell; the pairs belong to front-joint, where L252 binds.
- **#3940 (3e28f5db).** Pricing is the same per literal: the move and walk are unchanged and the output is held. Its slot price is UNKNOWN (no PMU on that head); it is taken as equal (issue-bound).
- **Held-out (dev).** The floor is the same per literal: 0.0456 rare events a literal, far moves 0.0165. There are 1.413x as many literals per row. The ceiling is the same **26.2% of the mtf stage**. The held-out whole-call share is UNKNOWN because there is no held-out stage table.
- **Bookkeeping.** 0 (no body). The bound charges every in-cell slot at its floor and grants every doubtful term.
- **Exactness.** Not applicable (STOP). The floors use bodies that are PROVED exact (C2's check).
- **Directions examined and how each dies.** All are in the bound above or in §1:
  - *Deferred byte resolution.* Bytes are needed at once for LF and ThinQ. A later resolver redoes the move: batch label unwinding costs about 16 slots a literal.
  - *Chunked permutation products.* Prior STOP: exact, loses.
  - *Rank-space consumption by Pass 1.* This is #3940's hold. A rank-indexed queue is wrong, because the rank-to-byte map changes every literal.
  - *SIMD recency vectors.* The XMM pair is shipped; the YMM lane swap is C2.
  - *Occupancy or age bitmaps with select (L3).* The chain is 5-10 cycles and saves no slots.
  - *Memory-resident list with overlapping 32-B vector stores.* The next 32-B head load spans 2-3 recent stores, so store forwarding fails at 11-15 cycles a literal.
  - *Per-word "no far rank" gate from a Pass-1 bitmap.* It saves 1 slot in the 54% of words that have no far rank (0.42 ms). The word branch mispredicts about 0.46 of the time, which costs 0.53 ms, before the extra bitmap.
  - *Rank-1 swap shortcut.* r=1 is 13.4%, so a branch mispredicts, and a blend costs more than it saves.
  - *Branch-free long runs and far moves.* These cost more slots than the mispredicts they remove.
- **Witness.** `cd /home/user/mibz2/research/explorations/paid-inversion-climb/synth/C/scripts && python3 mtf_census.py --json /tmp/mc.json && python3 mtf_bound.py --census /tmp/mc.json`
  - Inputs: `captures/` (16 blocks per MANIFEST, decoder pin 10ffe9de12b6), `research/cost-map/results/i9-stage-counters.json` and the hot-path slot table embedded in the script (from `hot-loop-chain-mtf-front/results/mca/hot-A.s`).
  - Key output: 10.556 cycles and 31.62 slots a literal, 0.771 ms a slot, in-cell 25.62 against floor 15.23, ceiling 8.53, move slots needed 6.34, PROVED lane swap True.
- **Next action.** None for this cell. What would reopen it is a target with a byte-granular cross-lane permute (AVX-512 VBMI `vpermb`): the move becomes about 5 slots and the ceiling becomes about 11.6 ms. Re-price this cell then. On the i9, the only open term is C2, and it should be read back for composition.
- **Verdict: stop.** Uncertainty: the slot price is 0.739-0.771, and the move floor is PRICED, not PROVED. Plausibility that any exact AVX2 body clears the bar: about 0.03.

### C2 `mtf-lane-swap-move`: one-YMM recency list, vperm2i128 + 2 vpshufb + vpor (marginal, kept for composition)

- **Signature.** `Syms -> Runs`, root_sig `Syms->Runs`. It changes only the representation of the recency head inside the front:
  RecencyHead from (f0, f1) XMM pair to X = [f0 | f1] YMM. It replaces the move portion of the mtf stage on master and
  on 3e28f5db (`ranks.rs` keeps the same move). This is not a second producer of records, Pass 1 or `ret_start`, but a native
  build would touch the same front as #3940 and must sit on top of it or be coordinated with its holder.
- **Mechanism.**
  - Compute Y = vperm2i128(X, X, 1), then X' = vpshufb(X, [a|c]) | vpshufb(Y, [b|d]).
  - The rows are the shipped STEPS rows regrouped by lane. The table is the same 64 B a rank and is static. Rows are addressed through one register (`add` once, no indexed load-op).
  - The byte is c = vmovd(xmm(X)) & 0xFF, as shipped.
  - Far moves (1.42%) extract the halves for `second()`, about 2 slots an event, which is 0.03 slots a literal.
- **Exactness.** PROVED by exhaustive check: ranks 0..31 on the identity list, so the move is content-independent. The script checks the shipped 4-shuffle body and the lane-swap body against the list move, and both are True. It runs a vpshufb simulation with the lane semantics and bit 7 zeroing.
- **Charged cost.** 9 move slots against the shipped 14 (un-laminated), which saves 5 slots a literal. That is **3.85 ms x1** at the width price and 3.70 at the oracle price. It contains V1f's 3-slot saving (2.31 ms); the two are not additive.
  - The new 5-cycle list recurrence (vperm2i128 3 + vpshufb 1 + vpor 1) is below the 10.56 cycles a literal.
  - The 256-bit ops are already licensed by the front's Pass 1.
  - Bookkeeping: 0.03 slots for the far-path half extraction. The table is static.
- **Screen (not timing).** On `mtf_hot_lane_swap.s`, llvm-mca -mcpu=skylake gives **10.23 cycles/iter against 8.62 for hot-A**, and Alder Lake gives 10.13 against 9.12.
  - Replacing vperm2i128 with a 1-cycle stand-in still gives 10.23, so the gap in the model does not come from the recurrence. Its cause is UNKNOWN.
  - This contradicts the Intel-VM measurement of d5e95794 (-3.9..-4.5%). It lowers plausibility.
- **Ceiling.** 3.85 ms; realistic 0-3.7 ms. **Below the bar; not refined further.** It is kept only for composition, together with the
  walk trim (at most 3 slots, 2.31 ms, from unrolling and rotation: `blsr` sets ZF so the `test` goes, `mov` and `jmp` go too). The best composition is at most about 6.2 ms.
- **Novelty.** Recombination: YMM_STEPS is d5e95794 (#1238 attempt 1) and V1f is L199. What is new here is the i9 slot pricing and the exhaustive check of the regrouped rows.
- **Witness.** The same scripts as C1 (`mtf_bound.py`: PROVED lane swap True, lane_swap_ms 3.70, realistic_width 3.85), plus
  `llvm-mca -mcpu=skylake -iterations=200 research/explorations/paid-inversion-climb/synth/C/scripts/mtf_hot_lane_swap.s` (10.23 cycles/iter)
  against `research/explorations/hot-loop-chain-mtf-front/results/mca/hot-A.s` (8.62).
- **Next action.** The cheapest step that raises or kills C2, done through the principal and not by this worker, is an i9 PMU readback of the existing d5e95794 YMM_STEPS arm and the
  existing V1f arm on `mtf_rle2`, giving retired slots and cycles a literal. Kill it if the slots fall by less than 3 or the cycles do not fall.
- **Verdict: marginal.** Uncertainty: high, since the screen and the VM disagree. Plausibility of a positive i9 saving: about 0.4.

## 4. Cell conclusion

STOP for `Syms -> Runs` on the i9 target.

- **Why the ceiling is short.** The mtf stage is issue-bound at 31.62 fused slots a literal, so a slot is worth 0.771 ms x1. Six of those slots are output (records, cursor, counts) held by #3940. The in-cell 25.62 slots have a generous exact floor of 15.23. That caps any exact body at **8.53 ms x1**, short of the 10.58 bar.
- **Binding term.** The binding term is the AVX2 32-entry move: it needs at least 9 slots against the 6.34 the bar would require.
- **The map's conclusion.** The map's conclusion holds for this cell: the remaining MTF/RLE2 time is instruction throughput in the move and walk, not visit structure or memory.
- **What is left.** The only open term is the composition leftover C2 (3.7-3.85 ms), which is UNKNOWN on the i9 and screened negative by llvm-mca. Its next step is a principal-run PMU readback of the existing arms.
