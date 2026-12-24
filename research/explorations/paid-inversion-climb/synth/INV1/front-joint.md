# INV1 front-joint: the joint front (RawRuns -> Runs 63.54; Syms -> Strips+ThinQ 56.49)

Inventor for cell `front-joint` of `explore--paid-inversion-climb` (wave INV1). Build-free: Python 3 +
numpy on the shared captures only; no compile, no corpus rebuild. Status: **complete**: two candidates,
FJ1 (marginal) and FJ2 (STOP). Evidence classes: PROVED (Lean file:line or an exhaustive check),
PRICED (counts times measured prices), UNKNOWN. All money is charged decoder CPU in x1 ms. No body here
has a wall time, and search effort is not reported as cost.

## 0. Cell, budgets, holds

- Holes (T.HOLES, direct route, x1 ms after the 3% bar):
  - `RawRuns -> Runs` budget 63.54 (it replaces scan+Huffman 41.586 + MTF 32.537 = 74.12).
  - `Syms -> ThinQ+Strips` budget 56.49 (it replaces MTF 32.537 + Pass 1 34.534 = 67.07).
  - The joint hole `RawRuns -> ThinQ+Strips` has budget_direct 98.08 and is minimal (scan+Huffman +
    MTF + Pass 1 = 108.66).
- Live hold: #3940 front-ranks (program-retained-ranks, head 3e28f5db) already fills `Syms -> ThinQ+Strips`.
  The MTF front queues Open's retained ranks and lists strips; the records and Pass 1 are gone. Its i9 result
  is CPU 0.934 [0.924, 0.945] of 1444 ms x4, about 23.8 ms x1 saved by the whole feature.
  - Every candidate here is priced on master and on 3e28f5db.
  - No candidate builds a second producer of Pass 1, the run records or ret_start.
- Measured i9 stage counters (research/cost-map/results/i9-prices.json, pin 3271d52f, 10t_direct; x1):

| stage | ms | insns | cycles | IPC | IPC outside mispredicts | mispredicts | per literal |
|---|--:|--:|--:|--:|--:|--:|---|
| huffman_scan | 35.60 | 335.9M | 174.5M | 1.93 | 2.19 | 1.190M = 4.34 ms | 22.2 insns over 1.649 symbols |
| mtf_rle2 | 32.54 | 428.4M | 159.9M | 2.68 | 3.05 | 1.086M = 3.96 ms | 28.3 insns, 10.56 cycles |
| pass1 | 34.53 | 430.6M | 169.4M | 2.54 | 2.97 | 1.358M = 4.96 ms | 28.4 insns |

- #3940 front-ranks on the i9: UNKNOWN, because the PR recorded only VM cycles. Two derivations from
  stages-final.txt agree:
  - front-ranks / front = 1.397 on the VM, so 1.397 x 32.54 = 45.5 ms;
  - (front+gate+Pass 1) ratio 0.690, so 46.3 ms.
  - Its i9 CPU gain (23.8 ms x1) is consistent with these.
  - Used here: **45.5 ms [37, 48]**, 565M insns (35-39 a literal, hand count; the VM cycle ratio gives about
    39), 1.21M-1.84M mispredicts.
- Joint front: master 102.68 ms (Huffman 35.60 + MTF 32.54 + Pass 1 34.53); **#3940 81.06 ms**
  (Huffman 35.60 + front-ranks 45.46). The magic scan (5.98) is outside the cell, because block starts
  are needed before any decode.

### 0.1 Counts on the captures (own Python)

`python3 research/explorations/paid-inversion-climb/synth/C/scripts/front_counts.py` holds a reference
inverse MTF + RLE2. The runs it decodes equal the maximal runs of `L` on all 16 blocks (exhaustive). m
and strips match blocks.md.

| pooled | n | literals | syms/lit | digits/lit | thin/runs | w1/thin | m/thin | m/n | rank<8 | <16 | <32 | rank 1 | streak | word crossings/lit |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| x1 (8 blocks) | 7,199,885 | 686,039 | 1.497 | 0.497 | 0.968 | 0.794 | 1.691 | 0.156 | 0.510 | 0.851 | 0.986 | 0.134 | 4.32 | 0.0234 |
| dev, held-out (8) | 7,199,802 | 969,672 | 1.530 | 0.530 | 0.975 | 0.721 | 1.776 | 0.233 | 0.533 | 0.832 | 0.984 | 0.170 | 3.36 | 0.0239 |

- Literal share against #3940's `MAX_LITERALS` (16% of `max_len`):
  - x1-b270 has 179,972 literals, 20.0% of 900,000. #3940 declines it, and it takes the old front and
    Pass 1.
  - Every other capture is at 5.7-14.7%. The dev blocks are 10.4-14.7%, so they are close to the gate.
- Held-out scaling: literals a byte 0.1347 against 0.0953, symbols a byte 0.2060 against 0.1426. Per byte,
  the joint front is 1.41-1.44x as large on held-out data.

## 1. STOPs that bind this cell (read first)

| lever | records | binding cost | free-oracle ceiling, x1 ms |
|---|---|---|--:|
| Huffman: LUT shape, packing, speculative phase, two cursors, SIMD lanes, SWAR streaks, small B, direct-compiled operands | L99 L110 L112 L113 L149 L150 L174 L181 (stops-b §summary) | instructions a symbol (shipped 2.08-2.09 symbols a lookup), packing loss, bookkeeping | two-lane 0.9156x = 3.01 |
| two Huffman lanes or two blocks interleaved | L84 | two lanes' 6-table roots (48 KiB) overrun L1d; the pipelined refill already hides part | (within the 3.01) |
| RLE2 executed in the Huffman LUT (on the chain) | L182 | 11 -> 56 insns a step, 5 spills, 6 CMOVs; "RLE2 must stay off the Huffman dependency chain" | none |
| two MTF chains in one thread | L109 | the kernels are branch/memmove-bound, not latency-bound: interleaving hides nothing | none |
| MTF list representation | L196, L201 | the list move is 32% of the front on a one-shuffle-port core, 0.4% on Golden Cove | all moves free 10.35 |
| finished (rank, run), bitmaps or symbols handed over | L252, L258 / #3978 | flush 1.4-1.8 against 0.7-1.3 saved | 2.30; no copy 2.70 |
| selector-run boundaries and batch counts | #3976, #3986 (automaton 1.110), #3984, symbol-counted jumps 1.81-1.92x, fixed-trip groups 1.033/1.037, run-end rewind 0.9962/1.0064 | boundary work moves, it does not vanish | all free 6.76; batch counts free 5.34 |
| table construction | L181 | direct compile 4.64x (40.1%) | 3.06 |
| carried rank packet | #3990 | front only 0.926/0.917, whole 0.971-0.995 | 3.77 |
| gated multi-literal MTF; stride table; run-charged arity | #3930 1.0117x/1.0312x; #3977; #3991 | mispredicts; table capacity | none |
| Pass 1 variants V1-V16 | L214-L223 | rescue "fewer records or fewer iterations"; #3940 took it | (inside #3940) |
| every mispredict of the joint front | (this cell, §2 FJ2) | branch-free forms charge every literal | 8.77-11.05 on #3940 |

Lean anchors:

- `mtf_list_rigid` (research/lean-bwt/LeanBwt/Observability/FrontRigidity.lean:93) and `mtf_state_isCoarsest`
  (:106): any cut inside MTF carries the whole list. No representation of the MTF state is coarser.
- `mtfPrefixNonComm` (research/lean-bwt/LeanBwt/BigLeaps.lean:81): prefix moves do not commute, so a group's
  moves cannot be composed in advance.
- `mtfToDomGap_eq_scanDom` (Observability/Pass1Induction.lean:294): folding Pass 1 into MTF is exact. This is
  #3940's push-back.
- `rawRunRecordCount_eq_merged_add_w127` (:310): conservation of the records that #3940 deletes.
- BigLeaps `tiledFront_saves_all` (:67): a 50-symbol tile deletes only SymBuf/Runs traffic, which is bounded
  by L258/#3978.

Unclosed in the record: L31's rescue "Huffman+MTF fusion (not closed)". Everything else in this cell's space
has a binding cost above. FJ1 is that fusion, priced.

## 2. Candidates

### FJ1 co-issued decode and queue (one instruction stream, one batch behind): MARGINAL

- **Signature.** `RawRuns -> ThinQ + Strips`. Syms is still written, as now, for the decline fallback. The
  new type `SymLag` (types.md) is the window of Syms that the last Huffman batch wrote, which the literal
  step reads during the next batch. root_sig: #4010 hole `RawRuns -> ThinQ+Strips` (budget_direct 98.08,
  minimal).
- **Replaces.** On #3940: huffman_scan 35.60 + front-ranks 45.5 (81.1). On master: huffman_scan + mtf_rle2
  (68.1), with Pass 1 unchanged.
- **Mechanism.**
  - Software-pipeline #3940's literal step (the `queue!` body: tzcnt/blsr on the lit word, width from the
    one word by bzhi/shr, STEPS shuffle, iota16 store at `slots[a].cur`, strip push) into the Huffman 4-lookup
    batch, in program order.
  - Each batch k issues its 74 chain-bound uops interleaved with the literal steps of the symbols that batch
    k-1 wrote: about 5 literals, 185 uops.
  - The lit/one bitmap words are built from SymBuf one 64-symbol word at a time, once Huffman's write
    cursor has passed it. This is the same work as #3940's bitmap pass, moved.
  - Huffman keeps its 14 chain registers. The front's scalars that do not fit (7 over 15 GPRs) live in
    memory as folded operands or spills.
  - The boundary, slow path and table-build code stays serial, as in the shipped loop (sf = 0.25 of Huffman
    cycles). The block's last batch drains through #3940's tail.
- **Novelty fact.** Huffman is latency-bound (IPC 2.19 outside mispredicts on a 7-cycle-a-lookup chain;
  29 cycles a batch for 74 uops). Front-ranks has independent per-literal work. Only a program-order
  interleave inside the 224-uop ROB lets one stream fill the other's idle slots:
  - tiles (BigLeaps L02) alternate phases longer than the ROB;
  - a handoff (L252) only moves the data;
  - two Huffman lanes (L84) double the 24 KiB of roots;
  - two MTF chains (L109) have no latency to hide.
  The work is the same set of operations (recombination). What is new is one instruction stream over two
  stages, with `SymLag`.
- **Exactness.** The same instructions run on the same values. The literal step reads only symbols already
  written (lag >= 1 batch), so ThinQ, Strips and the rows equal #3940's. T.possible(RawRuns -> ThinQ+Strips)
  = True. The schedule is PROVED only in the sense that the push-back is exact (Pass1Induction.lean:294).
  Gates:
  - `MIN_SHARE`: decided before the block from 50 x nSelectors >= nsym, which is an exact decline when even
    the bound fails; the exact test runs at the end.
  - `MAX_LITERALS`: one popcnt and compare per 64-symbol word. On crossing 16%, the front's work is dropped
    and the shipped front + Pass 1 run on the intact SymBuf.
  - Huffman errors still come first: the front's own limits are tested only at block end in #3940 ("thin
    runs are not held to max_len as they come, only at the end").
  - Cap::dense is tested at the end, as now.
  Malformed-input parity is UNKNOWN until the 7,200-file replay.
- **Counts** (x1): 24.97M symbols, 15.14M literals, 12.0M lookups (2.08 symbols each), 2.80M batches
  (93.2% of lookups); about 5 literals a batch; on the captures 1.497-1.530 symbols a literal.
- **Charged cost** (front_bounds.py lever 1; every term charged):

| item | count | charge |
|---|---|---|
| Huffman batch uops, fusable | 0.75 x 335.9M | issued in the fused stream |
| front-ranks uops | 565M (UNKNOWN +-7%) | issued in the fused stream |
| spills/reloads of 7 loop-carried scalars | 2.76 uops a literal = 41.8M | 2.9 ms at IPC 2.9 |
| control: lag test, ring/cursor, per-word literal count | 1 uop a literal = 15.1M | 1.1 ms at IPC 2.9 |
| boundary, slow and table-build part, kept serial | 0.25 x 174.5M cycles | 8.9 ms, no saving claimed |
| mispredicts, both streams | (0.75 x 1.19M + 1.21M) x 17.9 cycles | every one charged |
| predictor sharing (mixed history) | +5% [0, 10%] of those | 0.38 ms central |
| L1d overrun: 24 KiB of roots + about 16 KiB of slots/done/STEPS/queue tails > 32 KiB | | 0.5 [0, 1.0] ms |
| MAX_LITERALS abort waste on blocks above 16% (x1-b270-like: about 1 of 233; Pass 1 residual 0.5 of 70.8 Mcycles) | 80% of a block's literal steps | 0.45 [0.4, 0.75] ms |
| SymBuf still written and read (decline fallback) | 24.97M symbols | same as #3940, no saving claimed |

  - Bookkeeping total at the central point: about 5.3 ms (spills 2.9 + control 1.1 + predictor 0.38 + L1d
    0.5 + waste 0.45).
- **Savings** (separate minus fused cycles, x1 ms; IPC means outside mispredicts):

| IPC of the fused stream | 2.70 | 2.90 | 3.00 | 3.20 | 3.40 | 3.60 | 4.00 |
|---|--:|--:|--:|--:|--:|--:|--:|
| #3940, boundary serial (sf 0.25) | -1.5 | 3.0 | 5.1 | 8.8 | 12.0 | 15.0 | 19.9 |
| #3940, literal step also in the boundary path (sf 0) | -0.1 | 4.9 | 7.2 | 11.2 | 14.8 | 18.0 | 23.4 |
| master MTF front (sf 0.25) | -3.6 | 0.2 | 2.0 | 5.1 | 7.9 | 10.3 | 14.5 |

  - Ceiling: **23.4 ms** at the 4-wide issue floor, with every other charge at 0 (15.0-26.0 for front-ranks
    37-48 ms; batch-only body 19.9).
  - Realistic: **1.7 ms** (IPC 2.9, +5% mispredicts, L1d 0.5, waste 0.45), in a range of -3.8 (IPC 2.7) to
    8.3 (IPC 3.2).
  - Break-even IPC is 2.76; to clear the bar the fused stream needs **IPC >= 3.31**. Across front-ranks
    48-37 ms the thresholds are 2.66-3.18 for break-even and 3.16-3.92 for the bar. The best stage on this
    route today is mtf_rle2 at 3.05, and the separate pair averages about 2.59.
  - Master: break-even 2.89, bar 3.62, about 0.2 ms realistic. Dead on master.
  - Held-out: savings and costs both scale about 1.41-1.44x a byte, and the IPC thresholds are unchanged.
- **Uncertainty.** High: front-ranks' i9 cost, instruction count and mispredicts are derived, not measured.
  The high-end mispredict count costs every row 2.3 ms. The sustained IPC of a loop body of about 260 uops,
  with 5 loads, about 3 stores and 3-4 port-5 uops a literal, is unknown. SMT co-residency at 10t unpinned
  (literature.md F3) may already fill some of Huffman's idle slots.
  - Plausibility of clearing the bar: 0.1.
- **Prior records and STOP risk.**
  - L31 lists this fusion as its unclosed rescue.
  - L182 put RLE2 on the chain; this body keeps all front work off the chain.
  - L84 (L1d capacity) applies in part: about 40 KiB is hot.
  - L109's lesson is that interleaving helps only if one stream is latency-bound. Here Huffman is.
  - Spill risk as in L182/L233: Huffman's chain registers must not spill.
- **Witness.** `cd research/explorations/paid-inversion-climb/synth/C/scripts && python3 front_bounds.py`.
  - Inputs: research/cost-map/results/i9-prices.json (stage_counters_i9.default.10t_direct, pin 3271d52f);
    #3940 3e28f5db research/composition-probes/program-retained-ranks/results/stages-final.txt (VM Mcycles)
    and results/i9/split-wall.txt.
  - Key output: "break-even IPC 2.76, bar-clearing IPC 3.31"; "CEILING ... 23.4 ms [15.0, 26.0]"; "realistic
    central ... 1.7 ms". Counts: `python3 front_counts.py` (all 16 blocks exact).
- **Next action (cheapest kill).**
  1. A static throughput screen of three hand-written loop bodies (the shipped Huffman batch, #3940's
     literal step, and the fused body: one batch plus 5 literal steps, Huffman registers resident) with
     llvm-mca or uiCA for Skylake. llvm-mca-18 is installed. It compiles nothing, but this worker is limited
     to Python, so the principal schedules it.
     - Kill if the predicted fused cycles a literal exceed 0.87 of separate (that is, IPC below 3.31).
  2. Only if it survives, read #3940's front-ranks stage counters (insns, cycles, mispredicts) with the
     existing VM stage harness, then make one incremental native build of the fused loop on the shared
     replay harness.

### FJ2 two-loop joint-front levers on #3940: STOP

- **Scope.** Any body that keeps Huffman and the front as two loops and changes one lever: LUT shape,
  handoff representation, MTF list representation, carried rank packets, boundary handling, table builds,
  multi-literal steps, mispredict removal or strip dispatch. signature `RawRuns -> Runs` and
  `Syms -> ThinQ+Strips` (root_sig: the same two #4010 holes).
- **Bound.** Each lever's free-oracle ceiling, in x1 ms on the i9 scale, is below the 10.58 bar:
  - MTF list moves free 10.35 (32% of the front on a one-shuffle-port core; the moves are rigid,
    FrontRigidity.lean:93, so they cannot be made free);
  - boundaries free 6.76;
  - batch counts free 5.34;
  - carried packet 3.77;
  - table builds 3.06;
  - two-lane 3.01;
  - no-copy handoff 2.70;
  - finished pairs 2.30.
  - **Every mispredict of the joint front free is 8.77-11.05 on #3940.** The top of that range clears the bar
    only if at least 96% are removed at zero cost. The cheapest removal on record, branch-free strip dispatch
    (thin store and strip append on every literal, flag-advanced cursors), prices at +4 uops x 15.14M / 3.3 =
    3.75 ms against 0.75M misses x 3.65 ns = 2.74 ms. That is **-1.01 ms net**.
  - The ceilings overlap: mispredicts are part of the boundary and MTF shares. They cannot be summed into a
    body that clears the bar, because each lever's recorded binding cost (above) was paid on every unit.
- **Floors do not prove the STOP.** The chain (about 12-17 ms), a store a run (about 3), port-5 shuffles
  (3-12) and 4-wide issue (about 43) sit far below 81 ms. The STOP rests on the priced levers and on the record.
- **Witness.** `python3 front_bounds.py` (levers 2 and 3); stops-a §1-3, stops-b §summary, stops-c L196-L258.
- **Next action.** None for single levers. A lever returns only if its binding cost is removed, as FJ1
  removes L109's "no latency to hide" by pairing a latency-bound stage with an issue-bound one.

## 3. Cell conclusion

- On #3940 the joint front is 81.1 ms x1, and no two-loop lever clears the 10.58 ms bar (FJ2, PRICED;
  rigidity PROVED at FrontRigidity.lean:93). The map's conclusion holds for this cell's two-loop space.
- What it missed is one lever: running the latency-bound Huffman batch and #3940's issue-bound literal step
  as a single instruction stream (FJ1).
  - Its charged ceiling is 23.4 ms (15.0-26.0).
  - Its realistic saving is 1.7 ms (-3.8 to 8.3).
  - It clears the bar only if the fused stream sustains IPC >= 3.31 outside mispredicts. That is above every
    stage on the route today (best 3.05).
  - It is dead on master (needs 3.62).
- The verdict is marginal, kept for composition and for one static screen before any native build.
