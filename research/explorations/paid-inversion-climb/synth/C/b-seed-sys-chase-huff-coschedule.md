# b-seed-sys-chase-huff-coschedule: the next block's front inside the chase's idle slots

Inventor worker of `explore--paid-inversion-climb` (climb instance b). The seed pick comes from
[../W00/seed-seed-systems.md](../W00/seed-seed-systems.md): "Co-schedule the next block front (Huffman or inverse MTF)
into the chase idle issue slots | One placement, two partners". Its roots are `RawRuns->Tour` (207.28) and `Syms->Tour`
(165.70).

Build-free: Python 3 + numpy on the shared captures. The real selector sequences come from the pinned corpora through the
sibling parser `C/scripts/huff_headers.py`. The disassembly uses `objdump` on the already-built base arm. Nothing was
compiled.

Pins:
- decoder origin/master `10ffe9de12b6` (`/home/user/scratch/pic/base/src`);
- base arm binary `/home/user/scratch/pic/target-default/release/examples/pic_call` (sha256 `21b56028e2b31d64...`);
- captures per `../../captures/MANIFEST.json` (x1-b325, dev-b25 and the 16-block pool);
- `corpora/wikidata.bz2` (sha256 `82f65ace0731962d...`) and `corpora/pic-distinct-dev.bz2` (`ee08edee33420801...`);
- `research/cost-map/results/block-costs.tsv` (pairing).

Status: **COMPLETE**. Verdicts: C1 STOP, C2 marginal (kept for composition), C3 STOP.

Evidence classes are kept separate:
- PROVED: an exhaustive check or a Lean citation. None is needed here. Exactness is the determinism of two unchanged
  kernels.
- PRICED: counts times measured prices, with the derivation written out.
- UNKNOWN: everything the window model `C/scripts/cosched_ooo.py` predicts. It is a cycle model, not a measurement. It is
  used only to place an optimistic ceiling, and it is checked against measured controls (§4).

Search effort, charged decoder CPU and measured wall time are never mixed. No body here has a wall time.

## 0. Pick, budgets, holds

- **Partner A: Huffman of block i+1.** Root RawRuns->Tour, budget 207.28; the seed priced it at est 210.3, lb 187.8.
  - The seed's plan was to decode block i+1 in 10-15-symbol chunks between the lane rounds of block i's chase.
  - Its "about 22.5 idle issue slots a hop, 597M x1" was computed at the stale chase price (42.644).
- **Partner B: inverse MTF.** Root Syms->Tour, budget 165.70; seed est 175.1, lb 155.6. It must not produce run records
  (the #3940 hold), so it is priced on master and on 3e28f5db.
- **The chase price is about 29.2 ms x1, not 42.644** (`map/prices.md:120-124`).
  - Derivation: 0.98 ns a hop on par_fused times the 1.120 direct-route factor gives 1.10 ns, or 5.36 cycles at 4.881
    GHz, for each useful hop.
  - The chase issues 8.14 uops a useful hop (window model; callgrind screens 8.4-9.9 Ir a visit).
  - That leaves 4 x 5.36 - 8.14 = **13.3 idle issue slots a useful hop, 354M x1**, not 597M.
  - §4 shows that issue slots are not the binding resource.
- **Holds** (`map/live.md`):
  - `scanner-window-composition` (#4025) holds block.rs/huff.rs until 2026-12-25T01:34:38Z. C1 and C2 turn huff.rs's
    decode loop into a resumable cursor, so a build would wait for the release or go through the hold's owner.
  - `low-thread-open-unification` holds src/parallel.rs, lib.rs and read.rs until 2026-12-25T01:55:39Z. The
    next-Open-block claim that C1 and C2 need sits in src/placed/contiguous.rs, which is not held.
  - `program-retained-ranks` (#3940 head 3e28f5db) holds Pass 1, the run records and ret_start. C1 and C2 touch none
    of these:
    - Huffman writes Syms only.
    - The chase and the Huffman kernel are the same code on both heads.
    - Only the consumer of SymBuf differs (mtf_rle2 on master, front-ranks on 3e28f5db). It reads SymBuf later in
      both, so the pricing is identical on master and 3e28f5db.
    - C3's partner is the run-record producer on master. That is the conflict (§5 C3).

## 1. Prior records that bind a co-schedule with the chase

The kill-first items are the realised chase slowdown and spill pressure.

| record | what was measured | what it binds here |
|---|---|---|
| big-leaps L14 `k_l14` (docs/journal/2026-12-20-big-leaps.md:204) | a light, register-only XMM MTF partner inside a 4-lane chase (VM). **At an L2-warm 456 KiB working set, -13.2% to +7.4% of the partner was hidden**; L3-cold 4 MiB: +19% to +47% | our x1 links are 445 KiB a block (`map/theory-data.md` §3.9), which is the L2-warm case. A light partner realised about nothing there |
| big-leaps `k_l14_r` (:288-299) | 8-lane chase plus real mtf_rle2 on 24.97M real syms: **1.152-1.450x slower than sequential**; at 3/8 L3 (37.5%, nearest the i9's 32%), 1.249x D / 1.281x J | kills Partner B (C3). Binding: a partner 2.5x heavier than the chase saturates the ROB, branch predictor, SB and L1d |
| chase-prefetch-under-spelling (research/composition-probes/chase-prefetch-under-spelling/README.md) | the chase hidden under the previous block's spelling is 1.14-1.20x slower at natural link placement; lane state in memory, a prefetch a hop and loop exits cost 0.4-0.7 ns a hop | the realised slowdown of chase hops under co-scheduled work |
| L112 two cursors (stops-b.md:98-112; INV1/huffman.md:46) | two Huffman chains in one stream: the oracle split measured 0.82-0.89x against a census of 0.57-0.60 ("partly throughput-bound") | the closest same-kernel control for the window model (model: 0.594) |
| L84 (stops-a.md) | two-lane Huffman interleave: 48 KiB of roots overran L1d, 0.949x on Wikidata | L1d is already tight for one Huffman stream plus a streaming partner |
| L109 (stops-b.md) | two MTF chains: no latency to hide | Partner B has none either |
| the law-aware L1 law (docs/journal/2026-12-20-law-aware-mathematics.md) | latency hiding cannot pay on issue-, ROB- or port-5-bound stages. The stated exception is huffman_scan, "if it does not spill registers or L1d/L2" | **both exception conditions fail** for Partner A (registers in §2, LUT L1 hit rate of 58-76% in §3) |
| chase-lane-drain probe | shipped lane-step waste 26.8-28.7%; more anchors were a STOP (about 270 cycles each in the record) | C2 uses the drain differently and adds no anchors |
| INV1/front-joint.md FJ1 | Huffman interleaved with #3940's literal steps: ceiling 23.4 at the issue floor, realistic 1.7 | a different partner; not duplicated here |
| map/literature.md F2-F3 | two-block AMAC induction: 13.3 optimistic, about 1.7 expected | covers refilling idle drain lanes with block i+1's chase, so that is not a candidate here |

## 2. Disassembly facts (PRICED: counted from the binary)

- **The chase**, `run_out_u16_const_bits::<17,12>` at 0x53c00.
  - The inner loop (0x53f40-0x5407b) is 5 instructions a hop plus `add r12,2; jne` a step, which makes **62 uops a
    12-hop step**. The hop is `mov ebp,lane; shr ebp,0x11; mov WORD [rsp+r12+off],bp; and lane,0x1ffff;
    mov lane,[r13+lane*4]`.
  - It uses **all 15 GPRs**: 12 lanes (ebx, r14, r15, eax, ecx, edx, esi, edi, r8-r11), the temporary ebp, r12 (the step
    offset) and r13 (links).
  - The quantum epilogue is about 35-40 instructions a lane: lane-state stores and reloads, and 4 x 64 B tape stores.
- **Huffman**, `decode_runs_bmi2::<SymBuf>` at 0x455a0.
  - The 4-lookup multi-symbol batch (0x45800-0x4591f) is 72 instructions, 74 uops.
  - It uses about 13 GPRs: r15 (bit buffer), rbx (count), r8 (LUT), r9 (data), rsi (position), r11 (end), r10 (chunk),
    r13/r14 (cursors), r12, rbp, rdx, rax and rdi.
  - It **already spills 2 values**: [rsp+0xd0] stop_ck and [rsp+0x98] the batch pointer.
  - The r15 chain shr -> LUT load -> shlx costs about 7.24 cycles a lookup, 29 cycles a batch. The refill sits under the
    4th lookup.
- **The register floor for one instruction stream that carries both:**
  - During the hops, all 15 GPRs hold chase state. Every Huffman value live across the hop phase must be parked and
    restored: at least r15, rbx, r8, rsi and the SymBuf cursor, which is >= 10 uops. The bounds and the data base can
    be memory operands.
  - During a batch, at least 9 GPRs are Huffman's (5 live values plus 4 temporaries), so >= 9 chase values are parked
    and restored: >= 18 uops.
  - **The floor is therefore >= 28 uops a batch round trip at one batch a step.** Restoring r15 and rbx also puts a
    store-forward or XMM round trip (4-6 cycles) on Huffman's chain once a batch.
  - Switching every 2 steps halves the uops a batch, but the model shows it hides less (§4).

## 3. Counts on the captures (PRICED, exact replays)

`C/scripts/cosched_counts.py` replays the shipped anchor and lane schedule exactly (N = 96 anchors, QUANTUM 32, 12 lanes)
on all 16 captures and pairs blocks using `block-costs.tsv`.
- **Lane-steps a useful hop (exec/m)**: x1 pooled 1.286 (1.104-1.662 for single blocks); dev 1.238.
- **The terminal drain** is the set of quanta in which some lane is idle for the whole quantum because the anchors are
  exhausted.
  - It is 30.5% of quanta x1 (dev 26.9%).
  - These quanta carry 5.5-20.9% of useful hops, with 1.57-5.56 live lanes on average.
- Syms a useful hop: x1 0.915, dev 0.884.
- **Pairing**: there are 233 Open blocks and 198 tiny ones. 81.1% of Open blocks are followed by a tiny block, so the
  partner must be the next *Open* block in stream order. That needs a claim change in the Pool
  (`src/placed/contiguous.rs`).
  - Overlap capacity at the corrected chase, the sum of min(T_chase(i), T_huff(i+1)): perfect pairing 29.20,
    adjacent-Open 28.63, random 27.15.
  - Only 7.7% of blocks have T_chase > T_huff(next).

The Huffman decode loop x1 (`synth/INV1/huffman.md:106-112`):
- 4-lookup batches: 16.5 ms (2.80M batches);
- run boundaries: 5.0-6.8 (about 196.6k runs, each with one data-dependent exit);
- slow entries: about 1.0; chunk flushes: about 0.8.

That totals **23.3-25.1 ms**. The table build (3.06), the selectors (0.5-1.1), the unattributed 4-7 and the magic scan
stay serial in every body below.

**The cache replay** (`C/scripts/cosched_cache.py`) runs a two-level fully associative LRU (32 KiB / 256 KiB, 64 B lines)
over the shipped program order. Idle lanes sit on hot sentinel lines.
- x1-b325 has m/n 0.128 (the x1 mean is 0.127), 115,129 useful and 153,216 executed hops. For the chase alone: L1
  11.45%, L2 56.30%, L3 32.26%.
- Adding block i+1's stream raises the **chase's L3 share to 35.6-37.8%** and **cuts the LUT's L1 hit rate to 58-76%**
  (it depends on the rate), against about 100% for Huffman alone. The stream model:
  - real selectors parsed from wikidata.bz2;
  - LUT lines uniform over a table's 64 root lines (a near-optimal code makes the next 10 bits near-uniform);
  - a SymBuf line every 64 symbols and an input line every 64 B.
- dev-b25 has m/n 0.227 (the held-out regime is 0.2247). Under the co-schedule its chase L3 share is 58.6%.

## 4. Window model (UNKNOWN class: used only for the ceiling)

`C/scripts/cosched_ooo.py` is a cycle model of one Skylake/Comet Lake core:
- in-order 4-wide allocation and retirement; a 224-entry ROB, 97-entry RS, 72-entry LB, 56-entry SB and 12 fill buffers;
- 4 ALU ports, 2 of which take shifts and branches; 2 load ports; 1 store port;
- oldest-first dispatch, and eliminated moves;
- on a mispredict, younger uops are flushed and allocation resumes 16 cycles later. A squashed load keeps its fill
  buffer.

The programs are generated from the §2 disassembly. Chase load levels come from the §3 replay, and LUT line levels from
the fused replay.

**Calibration:**
- **The chase alone** on x1-b325 runs at 4.59 / **5.36** / 6.00 / 7.41 / 8.83 cycles a useful hop for an L3 latency of
  50 / 61 / 70 / 90 / 110 cycles.
  - At 61 cycles the model reproduces the corrected 1.10 ns, so 61 is the central case.
  - The atlas dependent L3 hop is 104 cycles at 10T (`rand_hop_l3_1m`, 21.27 ns). The model therefore decouples lanes
    less well than the core does at the true latency. The L3 = 90 rows bound that error, and they lower every saving.
- **Huffman alone** takes 32.0 cycles a batch; the shipped batch takes about 29.
- **Two Huffman chains** take 19.0 cycles a batch in the model, a ratio of 0.594, which matches the census of 0.57-0.60.
  The **measured ratio is 0.82-0.89** (L112).
  - On this closest same-kernel control, the model's gain is 2.3-3.7x too large.
  - Measured gain over model gain is 0.27-0.44.

**Results** are on x1-b325 at L3 = 61. At 0.9 batches a step, all 11,491 of the next block's batches run inside the
chase. The Huffman-alone reference carries the same boundaries.

| case | saving, cycles a batch | fused / sequential | Huffman hidden | share of chase | x1 ms (x 2.80M batches) |
|---|---:|---:|---:|---:|---:|
| batches only, spill 0 (fully associative / 8-way) | 16.90 / 15.69 | 0.806 / 0.820 | 50.5% | 31.5% | 9.69 |
| batches only, spill 12 | 15.29 | 0.825 | | 28.5% | 8.77 |
| batches only, spill 24 (fully associative / 8-way) | 13.52 / 12.18 | 0.845 / 0.860 | 40.4% | 25.2% | 7.76 |
| **with run boundaries**, spill 0 | 19.94 | 0.789 | 49.0% | 37.1% | 11.44 |
| with boundaries, spill 24 | 16.68 | 0.823 | 41.0% | 31.0% | 9.57 |
| with boundaries, spill 48 | 12.51 | 0.868 | 30.7% | 23.3% | 7.18 |
| with boundaries, 2 batches every 2 steps, 12 a batch | 13.98 | 0.852 | 34.4% | 26.0% | 8.02 |
| with boundaries, 2 batches every 2 steps, 24 a batch | 10.41 | 0.890 | 25.6% | 19.4% | 5.97 |
| batches only, L3 = 50, spill 0 / 24 | 17.10 / 13.99 | 0.785 / 0.824 | | | |
| batches only, L3 = 90, spill 0 / 24 | 13.17 / 9.46 | 0.878 / 0.912 | | | |
| rate 1.35 (more than one block's batches), spill 0 / 24 | 15.32 / 11.72 | 0.779 / 0.831 | 45.8% | 42.8% | |
| held-out dev-b25, rate 0.975, batches only, spill 0 / 24 | 20.29 / 17.29 | | 60.7% / 51.7% | 35.8% / 30.5% | |

What the table shows:
- **Chase hops slow down under co-scheduled work.** In the model the fused step rises from 48.3 cycles for the chase
  alone to 63.3-66.3 at rate 0.9, that is **+31-37% a hop**. The records show the same direction on the real core:
  1.14-1.20x under spelling, and 1.15-1.45x with MTF.
- **Why.** The chase reaches 5.36 cycles a useful hop only because 224 uops span 224/62 = 3.6 steps of 12 hops, which lets
  the lanes drift apart.
  - One batch plus its 28-uop switch shrinks the span to 224/164 = 1.37 steps.
  - The lanes then re-couple toward one L3 latency (61-104 cycles) a step.
  - **The binding resource is the ROB's span in chase steps, not issue slots.** The fused stream runs at only 2.06
    uops a cycle.
- **Spill pressure.** Every 24 uops of switching cost 3.3 cycles of saving a batch. Switching more coarsely to amortise
  them loses more than it saves.
- **The drain** (`C/scripts/cosched_drain.py`) takes **23.8% of chase cycles** on x1-b325 (129 of 399 quanta) and 26.1%
  on dev-b25.
  - A compact drain kernel alone, where only live lanes issue, saves 1.95% of the chase (1.14% on dev).
  - Batches placed in the drain only, at rate 2 with compaction, save 13.3% of the chase x1 (18.3% dev). Without
    compaction they save 11.0% (16.2%). Rate 3 adds nothing.

## 5. Candidates

### C1 `chase-huff-coschedule`: Huffman of the next Open block, one batch a chase step (STOP)

- **Typed signature.** `chase_with_front::<BITS, 12>(links_i: &[u32], anchors_i, tape_i: &mut [u16], cur: &mut
  HuffCursor<SymBuf>) -> ()`. It writes all of `Tour_i` and a prefix of `Syms_{i+1}`.
  - Holes: `(Links_i, RawRuns_{i+1}) -> (Tour_i, Syms_{i+1})`; root_sig RawRuns->Tour (budget 207.28).
  - `T.possible` is not needed, because each output is the shipped function of its own input.
- **Stages replaced.** None are removed. The body overlaps huffman_scan's decode loop for block i+1 (23.3-25.1 of
  35.604 ms x1) with the chase of block i (29.2 corrected), in one instruction stream.
- **Mechanism.**
  - After every 12-hop step of the shipped quantum loop, park the chase registers. Run one 4-lookup batch from the
    resumable `HuffCursor` (a new type, registered in types.md), then park it again.
  - A run end runs the shipped boundary code inline.
  - When block i's anchors run out, the cursor stays parked. Block i+1's remaining batches run after the chase.
  - Block i+1's MTF (or front-ranks) reads SymBuf after block i's spelling.
- **Exactness.**
  - The same instructions run on the same values. Huffman's output depends only on block i+1's bits and the cursor; the
    chase's depends only on `links_i`.
  - A Huffman error in block i+1 is latched in the cursor. It is raised where block i+1's Huffman would have run, after
    block i's output, so the error order is unchanged.
  - Output is written in block order, as now.
  - Malformed-input parity is UNKNOWN until the replay.
- **State bookkeeping** (charged on every unit):
  - **HuffCursor park and restore**: >= 28 uops a batch round trip (§2) x 2.80M batches = 78.4M uops x1.
    - Against a spill-free body that costs 19.94 - 15.99 = 3.95 cycles a batch, **2.27 ms**.
    - 15.99 interpolates the model's 24-uop and 48-uop rows at 28 uops.
  - **Run ends inside the fused loop**: 196.6k data-dependent exits, each of which now also flushes younger chase uops.
    This is inside the model rows.
  - **SymBuf_{i+1} is held across block i's spelling**, so 24.97 MB x1 is re-read from L3 instead of L2.
    - The floor is 0.03 ns/B, **0.75 ms**; realistic is 0.067 ns/B, 1.7 ms.
    - If spelling's output stream pushes it out of L3, the cost is 7.6 ms (`seq_read_dram_byte`, 0.3035 ns/B at 10T).
    - The other order, running block i+1's front before block i's spelling, sends the 248 KiB tape on that round trip
      instead, which is larger.
  - **Chase L2 pollution** by LUT, input and SymBuf lines raises the chase's L3 share from 32.3% to 35.6-37.8%. This is
    inside the model.
  - **Pairing**: the next-Open claim (81% of successors are tiny). The capacity loss is 2% (28.63 of 29.20),
    **0.2 ms**.
  - **The last block of each worker has no partner**: 10/233 = 4.3%, **0.4 ms**.
- **Counts** (x1): 2.80M batches, 196.6k runs, 26.57M useful hops (34.2M lane-steps), 233 pairs.
- **Charged saving.**
  - *Issue floor*, for comparison with FJ1: <= 24.2 ms, with the whole decode loop hidden. The fused time is >=
    max(29.2 for the chase, (216M + 336M uops)/4 = 28.3 ms). This floor cannot be reached, because of the window span
    above.
  - ***Ceiling***: 9.17 ms, less 0.75 + 0.2 + 0.4, = **7.8 ms x1**.
    - The 9.17 ms is 2.80M x 15.99 cycles / 4.881 GHz: the window model at the calibrated latency, with the spill at
      its 28-uop floor and every other charge at its floor.
    - Even the infeasible spill-free row gives only 11.44 - 1.35 = 10.1.
    - L3 = 90 lowers both figures by 22-30%.
    - To clear the bar, fused/sequential must be <= 0.780, that is 11.93 ms of saving over 52.5 ms sequential. The
      model's best feasible row is 0.823, and its spill-free row is 0.789.
  - ***Realistic***: 9.17 x 0.27-0.44 (the measured/model ratio from L112) gives 2.5-4.0. Less the SymBuf re-read (1.7)
    and pairing plus ends (0.6-1.0), that is **+0.7 ms** (range -0.2 to +1.7).
    - If the k_l14 L2-warm result (about nothing hidden) transfers, it is -2.6.
  - *Held-out regime*: on dev-b25 the model's saving a batch is 28% higher, because more hops reach L3. The verdict
    does not change.
- **Uncertainty**: high. The ceiling rests on a model that is 2.3-3.7x optimistic on its control. Plausibility of
  clearing the bar: **0.01**.
- **Prior records**: k_l14 (L2-warm), k_l14_r, chase-under-spelling, L112, L84, and the law-aware L1 law (its exception
  conditions fail).
- **Novelty**: a recombination. It puts the two shipped kernels into one stream across two blocks, with one new artefact
  type, `HuffCursor`.
  - The fact the seed relied on, idle issue slots (13.3 a useful hop, 354M x1), is true but not binding. The window's
    span in steps is.
- **STOP bound**: fused/sequential >= 0.789 even spill-free, in an optimistic model, against the <= 0.780 the bar needs.
- **Next action**: none. Reopen only with a chase whose step needs far fewer than 62 uops, so that a partner fits in the
  window. A native pairing probe of the shipped kernels on x1-b325 would kill it at fused/sequential > 0.78.

### C2 `chase-drain-huff-fill`: a compact drain kernel plus next-block Huffman, only in the terminal drain (marginal, kept for composition)

- **Typed signature.** `drain_with_front::<BITS>(live: LaneSet, lanes: [u32; 12], links_i, tape_i, cur: &mut
  HuffCursor<SymBuf>) -> ()`, entered when block i's anchors are exhausted.
  - Holes: `(Links_i, RawRuns_{i+1}) -> (Tour_i tail, Syms_{i+1} prefix)`; root_sig RawRuns->Tour.
- **Stages replaced.** None. The body overlaps part of huffman_scan's decode loop for block i+1 with the chase's terminal
  drain only. The drain is 30.5% of quanta x1 (exact) and 23.8% of chase cycles (model).
- **Mechanism: a new operation, drain compaction.**
  - At the first quantum with an idle lane and no anchor left, compact the live lanes into a k-lane monomorph. There are
    variants for k = 1..11, with one indirect dispatch each time k changes.
  - Each step then runs k hops and about 2 batches of block i+1.
  - While k <= 4, the batch keeps all its registers: k lanes, the links base and the tape cursor leave 9 GPRs free, so
    it runs spill-free.
  - While k > 4, it parks registers as in C1.
  - This is new against the chase-lane-drain probe, which only added anchors.
- **Exactness.** Compaction only permutes lane registers. Each lane still writes its own tape segment. Huffman is as in
  C1.
- **State bookkeeping:**
  - live mask and compaction: <= 11 moves plus one mispredicted dispatch each time k changes, at most 2,563 changes x1,
    **0.02 ms**;
  - parking while k > 4: 24 uops a batch, inside the model;
  - re-reading SymBuf for the 71.8% of block i+1's batches decoded in the drain: floor **0.54**, realistic 1.22;
  - pairing and ends: **0.3**.
- **Counts.**
  - 129 of 399 quanta are drain on x1-b325 (214 of 687 on dev-b25).
  - The drain holds 8,256 batches at rate 2 on x1-b325 (13,696 on dev-b25).
  - That is about 2.01M batches x1.
- **Charged saving.**
  - The model gives 82,272 cycles, 13.3% of the chase, which is 3.89 ms x1. Compaction alone accounts for 1.95% (0.57)
    of that.
  - ***Ceiling***: 3.89 - 0.54 - 0.3 = **3.0 ms**. That is below the bar, so it is not refined further.
  - ***Realistic***: 3.89 x 0.27-0.44 - 1.22 - 0.3 = **-0.5 to +0.2, about -0.1**.
  - Held-out: 18.3% of the chase (dev-b25).
- **Uncertainty**: high (model). Plausibility of clearing the bar: 0.
- **Novelty**: a new operation, drain compaction. The fact that makes it cheaper:
  - In the terminal drain, the shipped kernel still issues all 12 lanes' sentinel hops (62 uops a step) for 1.6-5.6 live
    lanes.
  - Compaction frees the window and, at k <= 4, the registers a partner needs.
  - It is the only placement here in which Huffman runs without spills.
- **Kept for composition.** The terminal drain (23.8-26.1% of chase cycles, at low MLP) is idle capacity for any light
  partner that needs no SymBuf-like handoff, for example a CRC or a prefetch for the block's own spelling.
- **Next action**: price a lighter partner with a pure-Python replay in `cosched_drain.py`, by swapping `huff_batch` for
  the partner's uops. Natively, a probe of the compact drain kernel alone on x1-b325 would confirm or kill the 0.57 ms.

### C3 `chase-mtf-coschedule`: inverse MTF of the next block inside the chase (STOP)

- **Typed signature.**
  - On master: `(Links_i, Syms_{i+1}) -> (Tour_i, Runs_{i+1})`, root Syms->Tour (165.70).
  - On 3e28f5db the partner is front-ranks: `(Links_i, Syms_{i+1}) -> (Tour_i, ThinQ_{i+1} + front state)`.
- **Stages replaced.** None are removed. It would overlap MTF (32.537 ms on master; front-ranks, about 45.5 ms and 565M
  instructions, on 3e28f5db) with the chase.
- **Hold.**
  - On master the partner is the run-record producer. Moving it into the chase changes held code.
  - A partner "without run records" would need the records produced elsewhere. That is a second producer, which is
    forbidden.
  - On 3e28f5db the partner also writes Pass 1, which is held too.
- **Window argument** (PRICED counts):
  - MTF is about 16 uops a hop (428M / 26.57M).
  - One chase step then carries 193 + 62 = 255 uops, more than the 224-entry ROB holds, so no lane decoupling is
    possible.
  - The L1 law classes mtf_rle2 as issue- and ROB-bound.
- **Record match**: `k_l14_r` measured the co-schedule as **1.152-1.450x slower than sequential**, that is -21% to -67%
  of MTF time. At the i9-like 3/8 L3 share it measured 1.249x and 1.281x.
  - Scaled to MTF's 32.537 ms x1, the best measured configuration (8/8 L3) is **-6.8 ms**; the i9-like one is -11.3 to
    -12.9.
  - On 3e28f5db the heavier partner can only be worse.
- **Ceiling -6.8 ms** (best measured case); **realistic -11.3 ms**.
- **Verdict: STOP**, stop_match big-leaps `k_l14_r` (docs/journal/2026-12-20-big-leaps.md:288-299). Plausibility 0.
  Next action: none.

## 6. Conclusion

For this target the map's conclusion holds, and the reason the seed missed can now be named. At the corrected price the
chase leaves 13.3 idle issue slots a useful hop, but issue slots are not what a co-scheduled partner competes for.

The twelve-lane chase reaches 5.36 cycles a useful hop because its 224-uop window spans 3.6 steps of 12 hops, which lets
the lanes decouple. A partner's uops shrink that span, and so does the parking forced by a 15-GPR file that both kernels
fill. The lanes then re-couple toward one L3 latency a step: +31-37% a hop in the model, and 1.14-1.45x in the measured
records.

- **C1** (Huffman at full load): the optimistic ceiling is 7.8 ms, under the 10.58 bar even before discounting the
  model's measured 2.3-3.7x optimism. Realistic +0.7 ms. STOP.
- **C2** (drain only, with lane compaction): ceiling 3.0, realistic about 0. Kept for composition, because the terminal
  drain is 23.8-26.1% of chase cycles at low MLP.
- **C3** (MTF): STOP by `k_l14_r`, which was negative at every L3 share.

Both holds are respected. No body touches Pass 1, the run records or ret_start, and C1 and C2 would touch huff.rs only
after `scanner-window-composition` releases it.

## Witness

All commands run from `research/explorations/paid-inversion-climb/synth/C/scripts`, with the pins above. The model rows
are deterministic.

| command | inputs | key output |
|---|---|---|
| `python3 cosched_counts.py` (0.4 s) | 16 captures, block-costs.tsv | `out/cosched_counts.json`: exec/m 1.286 x1, 1.238 dev; drain 30.5% / 26.9% of quanta; pairing 29.20 / 28.63 / 27.15; 81.1% tiny successors |
| `python3 cosched_cache.py x1 325` (about 1 min) | capture x1-b325 | `out/cosched_cache_x1-b325.json`, `out/cosched_levels_x1-b325.npz`: L1 11.45%, L2 56.30%, L3 32.26% |
| `python3 cosched_run.py calib` (16 s) | levels npz | `out/cosched_run_calib.json`: 4.59 / 6.00 / 7.41 / 8.83 cycles a useful hop at L3 = 50 / 70 / 90 / 110; two chains over one 0.594 |
| `python3 cosched_run.py fused 61` (about 8 min) | levels npz; wikidata.bz2 selectors via huff_headers.parse | `out/cosched_run_fused_61.json`: chase alone 617,319 cycles (5.362 a useful hop); rate 0.9, spill 0 / 24: 16.90 / 13.52 cycles a batch; LUT L1 0.717 |
| `python3 cosched_run.py drain 61` (about 4 min) | same | `out/cosched_run_drain_61.json` |
| `python3 cosched_sweep.py` (about 10 min) | same | `out/cosched_sweep.json`: L3 = 90, spill 0 / 24: 13.17 / 9.46; L3 = 50: 17.10 / 13.99; spill 12: 15.29 |
| `python3 cosched_bound.py` (about 6 min) | same, with boundaries every 18 batches | `out/cosched_bound.json`: 19.94 / 16.68 / 12.51 cycles a batch at spill 0 / 24 / 48; fused/sequential 0.789 / 0.823 / 0.868; two-step grouping rows 13.98 / 10.41 |
| `python3 cosched_cache.py dev 25 && python3 cosched_heldout.py dev 25` (about 5 min) | capture dev-b25; pic-distinct-dev.bz2 | `out/cosched_heldout_dev-b25.json`: 1.215 ns a useful hop; 20.29 / 17.29 cycles a batch; drain only 15.75 |
| `python3 cosched_drain.py x1 325; python3 cosched_drain.py dev 25` (about 8 min) | same | `out/cosched_drain_*.json`: drain 23.8% / 26.1% of chase cycles; compaction alone 1.95% / 1.14%; drain fill with compaction 13.3% / 18.3% |

The model is `cosched_ooo.py`, and the scenario helpers are in `cosched_run.py`. Later edits added boundaries, grouping,
compaction and timing marks. They left the default path cycle-identical: a rerun of the calibration matched every count.
