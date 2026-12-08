# The Cells step under hardware counters: instruction-bound or latency-bound? (swarm task T5)

- **Investigation:** `grothendieckian-synthesis--cells-step-counters`
- **Mechanism:** `cells-step-hardware-counters`
- **Task:** T5 of [the routing-and-spelling journal's swarm tasks](../../../docs/journal/2026-12-08-routing-and-spelling/README.md#tasks-for-the-swarm-mined-from-this-entry-not-for-the-steering-chats): "Run the workstation counter recipe framed in MONODROMY 1 §8 item 1 on the Cells step (IPC, cycles per step, memory-level parallelism). *Question:* do lanes need SIMD, or is overlap enough?"
- **Framing:** [MONODROMY 1 §8 item 1](../../../docs/journal/monodromy/2026-11-10-rauzy-veech.md#8-open-ranked-ceiling--cheapest-falsifier--gate) asked for "one workstation recipe for hardware counters a stage (no PMU here or on its machine) and for 1 against 10 pinned copies". No such recipe ran: `frontier.py evidence` finds no counter record of the Cells induction step. The closest prior records are MONODROMY 1 §6.2's callgrind counts (instructions and modelled misses, no clock) and the 27 November dissection (`frontier/dead-ends.tsv`, EagerCells: a 228-instruction `induce_cells` loop at 22 to 24 ns a step inside the whole decoder), neither of which separates instructions from latency.
- **Recipe:** `just bench-cells-step-counters` (`physical.sh`). Purpose: mechanism. **Diagnostic only**: no production change, adoption or release gate follows (RULES C1a).

---

## Frozen registration (8 December 2026, written before any i9 data)

### 1. Question

On the i9-10900K, is one step of MONODROMY 1's Cells induction (`Kernel::induce_cells` in `examples/rauzy.rs`, a cell cut at the end of both orders) limited by the instructions it issues or by the latency of what it waits for? The lane proposals of the 8 December exchange (T3, T4; the 17:01Z lane accounting) run several independent segments of the induction on one core. If the step is latency-bound, interleaving independent lanes fills idle issue slots and overlap alone can pay. If it is instruction-bound, lanes only add work unless each step takes fewer uops, which means SIMD or a leaner step.

### 2. Harness (`harness/`)

The kernel is `examples/rauzy.rs` **unchanged**: `build.rs` checks its SHA-256 against `eff14da0…` (its digest since #351, also pinned in the cells-live evidence), turns its 46 inner doc comments into plain comments so that it can be `include!`d, and changes no code line. The crate is built `--locked --release` with the root's release profile (fat LTO, one codegen unit). The harness adds no `unsafe`.

`cells-step-counters MODE FILE 1 65536 40`, on Wikidata x1 (`bench/wikidata.json`, SHA-256 `82f65ace…`, 233 blocks of at least 65,536 rows):

1. **Load and check (both modes):** each block is scanned, MTF-decoded and inverted by the walk. Its run records are made, and the Cells kernel's bytes are asserted equal to the walk's. Only the records, n and the primary index are kept. The kernel's own step count (`induce_cells::<true>`) is recorded: 27,439,756 steps over the 233 blocks.
2. **Loop, 40 times over all blocks:** mode `slots` runs the order stage (`slots`) alone. Mode `step` runs `slots`, then `induce_cells::<false>()`, with the result kept by `black_box` and folded into a checksum. Both modes read the clock at the same three points per block.

Every counter's `step` total less its `slots` total is the induction's alone, over 40 × 27,439,756 steps per copy. The summed clock of the induction calls (`induce_ns`) is an independent check on that difference.

VM development (4 vCPUs, no PMU, indicative only): load 5.1 to 5.2 s; the loop at 3 repetitions took 0.27 s in `slots` and 1.02 s in `step`; 8.87 ns per step by the clock, against MONODROMY 1's 7.7 ns.

### 3. Cells and schedule

- **Host:** i9-10900K (`ideal_screen.check_host`, strict), `perf` on PATH, baseline codegen (`check_baseline_env`).
- **Copies:** 1 copy on the first CPU of physical core 2 (MONODROMY 1's pin) is the **primary** cell. 10 copies, one on the first CPU of each physical core, are the **secondary** cell: §8 item 1's contended condition. Each copy runs under its own `perf stat -x,` and `taskset`, all started together.
- **Event groups:** six, each with `cycles` and at most three programmable events. At most one event per group is of the kinds that some Skylake-family parts restrict to one counter (`L1D_PEND_MISS.*` and the L1D-miss stall), so nothing should multiplex. Encodings are from Intel SDM vol. 3B (6th to 10th generation Core):
  - G0 `instructions`, `UOPS_RETIRED.RETIRE_SLOTS`, `branch-misses` and `task-clock` (software);
  - G1 `UOPS_ISSUED.ANY`, `IDQ_UOPS_NOT_DELIVERED.CORE` and `INT_MISC.RECOVERY_CYCLES`;
  - G2 `CYCLE_ACTIVITY.STALLS_TOTAL`, `.STALLS_MEM_ANY` and `.STALLS_L1D_MISS`;
  - G3 `L1D_PEND_MISS.PENDING`, `MEM_LOAD_RETIRED.L1_MISS` and `CYCLE_ACTIVITY.STALLS_L2_MISS`;
  - G4 `L1D_PEND_MISS.PENDING_CYCLES`, `MEM_LOAD_RETIRED.L2_MISS` and `.L3_MISS`;
  - G5 `OFFCORE_REQUESTS.DEMAND_DATA_RD`, `OFFCORE_REQUESTS_OUTSTANDING.DEMAND_DATA_RD` and the same with cmask 1.
- **Schedule:** 5 repeats. In each repeat, both copy cells run (1 then 10 in even repeats, 10 then 1 in odd), each of the six groups, and both modes (`slots` then `step` in even repeats, reversed in odd). That is 120 cells. Each cell is preceded by a 1 s settle, has a 240 s timeout per copy, and is measured within a 2,700 s cap. Package temperature is recorded before each cell.

### 4. Figures (per Cells step; each repeat's differential, then the median over the 5 repeats)

Let c be the step's cycles from G0's own run, and c_g the cycles of group g's run.

- cycles, instructions, uops (retire slots), IPC = instructions / c, branch misses;
- **top-down level 1** (Skylake, 4 slots a cycle):
  - retiring = uops / 4c;
  - frontend = IDQ_UOPS_NOT_DELIVERED / 4c₁;
  - bad speculation = (UOPS_ISSUED − uops + 4·RECOVERY_CYCLES) / 4c₁;
  - backend = 1 − the other three;
- stall fractions: STALLS_TOTAL, STALLS_MEM_ANY and STALLS_L1D_MISS over c₂, and STALLS_L2_MISS over c₃;
- **memory-level parallelism:** MLP(L1D) = PENDING / PENDING_CYCLES (mean L1D misses outstanding while any is), and MLP(offcore) from G5; L1, L2 and L3 miss loads a step;
- **overlap ceiling** = 1 / retiring: the most that perfect interleaving could gain before issue width binds;
- the clock check: induce_ns a step × (G0's cycles / task-clock).

### 5. Decision rule (frozen)

**VOID** (no verdict) if:

- a registered cell is missing or duplicated;
- a copy fails, times out or prints no record (this includes the harness's byte check);
- an event is not counted, or is enabled below 99.9% (multiplexed);
- blocks, rows, records, steps or loop repetitions differ between any two copies;
- the step mode's checksum differs between any two runs.

**UNRESOLVED** for a copy cell (the grid is valid, but the figures do not answer the question) if:

- any repeat's differential cycles a step are not positive;
- cycles a step vary more than 1.10× across the 5 repeats;
- the median counter cycles and clock cycles a step disagree by more than 15%;
- the six groups' median cycles a step differ by more than 1.10×.

Otherwise the cell takes the **first** class that holds, on the medians:

| class | condition | answer to T5 |
|---|---|---|
| BRANCH-BOUND | bad speculation ≥ 0.20 | overlap is not enough: lanes need branch-free steps (selects or SIMD) |
| FRONTEND-BOUND | frontend ≥ 0.30 | neither: fetch and decode bind, and wider loop bodies make it worse |
| INSTRUCTION-BOUND | retiring ≥ 0.60 | lanes need SIMD or fewer uops a step (overlap headroom under 1.67×) |
| LATENCY-BOUND-MEMORY | retiring ≤ 0.40 and STALLS_MEM_ANY ≥ 0.30 of cycles | overlap is enough (≥ 2.5× issue headroom); the stall is memory |
| LATENCY-BOUND-CORE | retiring ≤ 0.40 | overlap is enough (≥ 2.5× issue headroom); the stall is the core's dependency chain |
| MIXED | otherwise | partly: 1.67× to 2.5× of headroom; a first lane gain needs no SIMD, but SIMD is not excluded beyond it |

The **verdict** is the 1-copy cell's class. The 10-copy cell is reported beside it with its own class and with its cycles a step over the 1-copy cell's. It does not change the verdict.

**What it settles:** whether a lane kernel for the induction (T3's scheduler, T4's cold reads) should first be built as scalar interleaved lanes (the LATENCY classes, and MIXED) or needs a SIMD step design from the start (INSTRUCTION-BOUND, BRANCH-BOUND). FRONTEND-BOUND sends the next step to code layout before lanes. MLP says how much overlap the step already has: MLP(L1D) near 1 with high memory stalls is the strongest case for lanes.

**What it does not settle:** §8 item 1's own conjecture (cells ÷ production at 10 copies no more than at 1) needs a production arm, which this recipe does not run. It also does not settle whether a lane kernel would be faster: that is a timing of a kernel not yet written. Differential limits: `slots` in step mode runs after the previous block's induction, not after the previous block's `slots`. Its cache state therefore differs slightly, which is charged to the step. The clock check bounds the error. At 10 copies, the `slots` mode's co-runners are lighter than the `step` mode's.

### 6. Prediction (recorded before data, not scored)

The step chases slot reads whose addresses come from the previous step. A block's slot region (about 70,000 letters, two orders of 24-byte slots, over 3 MB) is larger than the i9's 256 KiB L2. So the likely class is **LATENCY-BOUND-MEMORY**, with retiring 0.3 to 0.45 and MLP(L1D) under 2. The next likely class is MIXED. The VM's 8.87 ns a step is about 28 cycles at the VM's clock.

### 7. Budget

One attempt. The build takes about 2 minutes. The measurement is 120 cells, each about 6 to 15 s on the i9 (the load and check about 2.5 s, plus 40 loop repetitions), plus settles, under the 2,700 s cap. Expected about 30 minutes in all.

---

## Result

Pending the i9 run (`receipts/bench-cells-step-counters/`).
