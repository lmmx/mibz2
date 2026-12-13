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

### 1. Evidence verification (readback of `cells-step-counters/run-20261209T094717Z`)

| Check | Expected / frozen | Observed | Status |
|---|---|---|---|
| Receipt (`origin/evidence`) | `receipts/bench-cells-step-counters/20261209T094712Z-f2c246363c7e/` | `started.json` (`7a34631f`), `evidence.json` (`92ba576e`), `ended.json` (`98703bb6`, `exit=0`, `09:47:12Z`–`10:33:25Z`) | PASS |
| Evidence bundle & SHA-256 | `cells-step-counters/run-20261209T094717Z.tar.gz` (`79cf79011f0f`) | `b006c6bffebdb0fc669c3ee69786d6bbd332129b45282cb3345e5e41d79e0e37` (`57,883` B; matches `.sha256`, `evidence.json`, and `sha256sum`) | PASS |
| Pin commit | PR `#2910` merge commit | `f2c246363c7ee15721312fba2dd6f6b1df73642a` (`commit.txt` matches receipts; zero diff to `master` `01f75505` in `research/synthesis/cells-step-counters/`) | PASS |
| Kernel source pin | `examples/rauzy.rs` unchanged | `eff14da07eef398780c7d95fe1b0cb0612715b0136b77dc98c8ed3f12fdf8545` (matches `meta.json`, `build.rs`, and `master`; binary `4d8d8197f9be…`) | PASS |
| Corpus pin | Wikidata x1 (`bench/wikidata.json`) | `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`233` blocks, `209,697,662` rows, `16,320,934` records, `27,439,756` steps × `40` reps) | PASS |
| Host & execution conditions | i9-10900K, baseline codegen, core-pinned | `i9-10900K` (10C/20T, 32 KiB L1d, 256 KiB L2, 20 MiB L3), Linux `6.8.0-57-generic`, `rustc 1.99.1` / LLVM `23.1.1`, `governor=powersave`, `no_turbo=0`, `aslr=2`, `perf_event_paranoid=0`, `cpu_quota=unlimited`; 1 copy on CPU `2`, 10 copies on CPUs `0–9` | PASS |
| Grid, multiplexing & exactness | 120 cells, ≥ 99.9% enabled, single fold | `120/120` cells, `660/660` copy runs `rc=0`, min enabled `100.0%` (zero multiplexing), single fold `7757694247299049472` after load-time `assert!(out == walked)` on all 233 blocks | PASS |
| Thermals & frequency stability | Stable clocks across repeats & groups | 1-copy temp `36.0–77.0 °C` (median `42.0 °C`), `5.295–5.296 GHz`; 10-copy temp `38.0–66.0 °C` (median `50.0 °C`), `4.899–4.901 GHz` | PASS |
| Frozen scorer rescore | `physical.py score` unchanged | Byte-identical reproduction of `score.json` and `outcome.txt`; `test_physical.py` `11/11` OK | PASS |

### 2. Frozen verdict

- **Primary (1 copy, pinned to core 2):** **`VALID MIXED`** — *"partly: overlap has 1.67× to 2.5× of issue headroom; SIMD is not required for a first lane gain, nor excluded beyond it."*
- **Secondary (10 copies, pinned to cores 0–9):** **`LATENCY-BOUND-MEMORY`** — `179.2` differential cycles/step (`5.93×` of 1 copy; `163.2` clock cycles/step, `33.32 ns/step` = `5.84×` of 1 copy). Does not change the primary verdict (§5).

### 3. Per-step hardware counters (medians across 5 alternating repeats)

Every figure is the `step − slots` differential over `40 × 27,439,756 = 1,097,590,240` Cells steps per copy (`7.6421` decoded bytes/step).

| Metric | 1 copy (primary) | 10 copies (secondary) | 10 / 1 ratio |
|---|---:|---:|---:|
| Frozen class | `MIXED` | `LATENCY-BOUND-MEMORY` | — |
| Cycles / step (G0 differential) | `30.20` | `179.20` | `5.93×` |
| Clock cycles / step (`induce_ns × GHz`) | `30.21` | `163.24` | `5.40×` |
| Clock disagreement (`≤ 15%` gate) | `0.05%` | `9.44%` | — |
| `induce_ns` / step (`ns`) | `5.704` | `33.318` | `5.84×` |
| `slots_ns` / step (`slots` → `step` mode, `ns`) | `2.120` → `2.121` (`+0.001`) | `6.941` → `9.995` (`+3.054`) | — |
| Core frequency (`GHz`) | `5.295` | `4.900` | `0.925×` |
| Repeat cycles spread (`≤ 1.10×` gate) | `1.007×` | `1.013×` | — |
| Group cycles spread (`≤ 1.10×` gate) | `1.005×` | `1.011×` | — |
| Instructions / step | `63.79` | `63.98` | `1.003×` |
| Uops retired / step | `62.81` | `63.16` | `1.005×` |
| IPC (`instructions / cycles`) | `2.11` | `0.36` | `0.17×` |
| Branch misses / step (`MPKI`) | `0.193` (`3.03`) | `0.194` (`3.04`) | `1.006×` |
| Top-down: **retiring** | `0.520` | `0.088` | `0.17×` |
| Top-down: **frontend** | `0.009` | `0.005` | `0.55×` |
| Top-down: **bad speculation** | `0.092` | `0.016` | `0.17×` |
| Top-down: **backend** | `0.379` | `0.891` | `2.35×` |
| Overlap ceiling (`1 / retiring`) | `1.92×` | `11.35×` | — |
| `STALLS_TOTAL` / cycles (`cyc/step`) | `0.228` (`6.90`) | `0.862` (`154.69`) | `3.78×` (`22.4×`) |
| `STALLS_MEM_ANY` / cycles (`cyc/step`) | `0.139` (`4.20`) | `0.412` (`74.13`) | `2.97×` (`17.6×`) |
| `STALLS_L1D_MISS` / cycles (`cyc/step`) | `0.058` (`1.74`) | `0.384` (`69.08`) | `6.66×` (`39.6×`) |
| `STALLS_L2_MISS` / cycles (`cyc/step`) | `0.044` (`1.32`) | `0.280` (`50.36`) | `6.45×` (`38.2×`) |
| `load_l1_miss` / step | `0.387` | `0.398` | `1.03×` |
| `load_l2_miss` / step | `0.123` | `0.180` | `1.46×` |
| `load_l3_miss` / step | `0.000003` | `0.03234` | `~10⁴×` |
| `offcore_ddr` reads / step | `0.142` | `0.209` | `1.47×` |
| `MLP(L1D)` (`PENDING / PENDING_CYCLES`) | `1.39` | `1.47` | `1.06×` |
| `MLP(offcore)` | `1.35` | `1.26` | `0.93×` |
| `l1d_pending_cycles` / cycles | `0.226` | `0.428` | `1.90×` |
| Implied `induce_cells` rate (per core / agg.) | `1.340 GB/s` / `1.340 GB/s` | `0.229 GB/s` / `2.294 GB/s` | `1.71×` agg. |

**Accounting for the 10-copy clock check (`9.44%`, within the `15%` bound):** At 1 copy, `slots_ns/step` is virtually identical in `slots` and `step` modes (`2.120` vs `2.121 ns/step`, `+0.01%` of `induce_ns`), so counter and clock cycles agree to `0.05%`. At 10 copies, `slots_ns/step` rises from `6.941 ns/step` (`slots` mode) to `9.995 ns/step` (`step` mode): `+3.054 ns/step` (`+9.14%` of `induce_ns`, or `+14.96 cycles/step` at `4.900 GHz`), which accounts for `94%` of the `+15.96 cycles/step` gap between differential counter cycles (`179.20`) and direct `induce_ns` clock cycles (`163.24`). This matches the co-runner and cache-state differential caveat registered in §5; even on pure direct-clock `induce_ns` alone, 10-copy `induce_cells` slows `5.84×` (`5.40×` in clock cycles).

### 4. What this rules in and rules out (eager `examples/rauzy.rs::Kernel::induce_cells` only)

- **Ruled IN (1 copy):** Eager `induce_cells` is **`MIXED`** (`retiring = 0.520`, `IPC = 2.11`, `backend = 0.379`, `stalls_mem_any = 0.139`, `bad_spec = 0.092`, `MLP(L1D) = 1.39`). One copy's touched working set (~7–8 MB across `tops`, `bots`, `arena`, `rules`) fits completely inside the i9-10900K's 20 MiB L3 (`l3_miss_loads ≈ 0`), and `induce_cells` already issues `ahead!` software prefetches. Scalar lane interleaving has `1.92×` issue headroom before 4-wide retire binds (no SIMD required for a first lane gain), while gains beyond `~1.9×` at 1 copy require fewer uops/step (leaner step or SIMD).
- **Ruled IN (10 copies):** Under 10 pinned copies, `10 × ~7–8 MB` overflows the shared 20 MiB L3 (`l3_miss_loads` jumps from `~0` to `0.03234/step`, `stalls_l2_miss` from `4.4%` to `28.0%`, `stalls_mem_any` from `13.9%` to `41.2%`, `stalls_total` from `22.8%` to `86.2%`, `backend` to `89.1%`), shifting the step completely to **`LATENCY-BOUND-MEMORY`** with `MLP(L1D)` still only `1.47` and aggregate 10-core `induce_cells` scaling crushed to `1.71×` (`2.29 GB/s`). Note also that `stalls_total − stalls_mem_any` rises from `0.089` (`2.69 cyc/step`) at 1 copy to `0.449` (`80.6 cyc/step`) at 10 copies; `RESOURCE_STALLS.SB` was not in G0–G5 so this non-demand-load backend stall is unattributed (partly `slots` spillover, and consistent with store/RFO pressure from eager Cells' scattered 24-byte slot writes under L3 eviction). Any multi-worker lane design that multiplies per-core working set (e.g., multiple whole blocks per core) would worsen this L3 cliff; reducing active footprint per core or overlapping within a single block targets the actual 10-copy bottleneck.
- **Ruled OUT (for eager `Kernel::induce_cells`):**
  - **Frontend-bound:** ruled out at both 1 copy (`0.9%`) and 10 copies (`0.5%`).
  - **Branch-bound (`bad_spec ≥ 0.20`):** ruled out at both 1 copy (`9.2%`, `0.193` branch misses/step, `3.03` MPKI) and 10 copies (`1.6%`); bad speculation is a real secondary cost at 1 copy, not the primary bottleneck.
  - **Pure instruction-bound (`retiring ≥ 0.60`):** ruled out at 1 copy (`0.520`) and at 10 copies (`0.088`).
  - **The pre-data 1-copy `LATENCY-BOUND-MEMORY` prediction (§6):** falsified at 1 copy because one copy stays L3-resident (`l3_miss_loads ≈ 0`, `stalls_mem_any = 0.139 < 0.30`).
  - **Claiming `> 1.92×` solo speedup from pure overlap without cutting uops/step:** ruled out by `retiring = 0.520` (`62.8` uops/step).

### 5. Scope boundary: distinct from full-decoder T97 and steering

- **Eager induction counters (T5) ≠ full-decoder T97.** This run measures MONODROMY 1's unchanged eager `examples/rauzy.rs::Kernel::induce_cells` (`eff14da0…`) in an isolated loop (`step − slots` over pre-loaded run records, 40 warm reps), with no Huffman scanner, no MTF/RLE2 run formation, no writer/emission, no RLE1/CRC, no parallel worker pool, no `OpenCells` with `LazyCells` fallback (the shipped 8–10-worker i9 route), and none of the `#2946`/`#2953` splice or lazy kernels. By contrast, **T97** (`docs/journal/2026-12-08-routing-and-spelling/README.md`, 10:00Z–10:01Z) is the full 10-thread shipped parallel decoder phase table on i9 (scanner separated from workers, actual inverse-kernel route frequency per block, all worker phases normalised by decoded bytes).
- **Diagnostic only; does not change the steering direction.** Per §1 and RULES C1a, no production change, adoption, new i9 run, or packet revival follows. The steering exchange (`docs/journal/2026-12-08-routing-and-spelling/README.md`, 10:01Z) remains paused pending **T97**; the 10-copy L3 collapse observed here reinforces why full-decoder 10-thread T97 cannot be inferred from single-core or isolated eager `Cells` counters.
