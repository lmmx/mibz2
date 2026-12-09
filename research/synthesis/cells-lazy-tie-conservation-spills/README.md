# Lazy Tie-Slot Conservation and Register-Spill Elimination on W16 Cells (`induce_lazy_splice`)

- **Investigation:** `grothendieckian-synthesis--cells-lazy-tie-conservation-spills`
- **Mechanism:** `cells-lazy-tie-slot-conservation-and-spill-elimination`
- **Scope boundary:** Leaves T95 (width-1 tie-streak batching, held by sibling), T96 (step-outcome lookahead/branchless, held by sibling), equal-word packets (closed), and `write_owned` (unmodified) completely untouched.
- **Draws on (pinned to `24298cd79e2a39c8675ea9a6dd312d13d5a03c64`):**
  - `docs/journal/2026-12-08-exchange/0848-claude.md` (round 48: three construction-constant levers — geometry, mispredictions, spills)
  - `research/synthesis/cells-phase-chain-splice/src/lib.rs` (#2946 unchanged `induce_lazy_splice` baseline: 95.21 Ir/cell, 508.85 ms container wall)
  - `research/synthesis/cells-phase-cut-attribution/README.md` (T92 #2953: `induce_lazy` spends 33.00% Ir, 36.88% Dr, 30.75% Dw in spills & loop control)
  - `src/cells_lazy_induce.rs` (shipped `induce_lazy`)

---

## Frozen registration (written before any census, disassembly, execution or timing)

### 1. Question

After merged #2946 (`induce_lazy_splice`), lazy W16 Cells induction drops from 110.63 → 95.21 Ir/cell (−13.94% Ir, 0.8816× container wall on 233 Wikidata blocks), yet still costs **+74.4% more instructions per cell** (95.21 vs 54.58 Ir/cell) and **+76.1% more container wall time** (508.85 ms vs 288.99 ms) than eager `splice_geo`. With width-1 tie-streak batching (T95) and step-outcome lookahead (T96) held by sibling peers, we investigate the remaining **two orthogonal lazy-kernel overheads** on top of the unchanged #2946 `lazy_splice` baseline:

1. **Exact Lazy Tie-Slot Conservation (Deferred Settlement & Dead-Slot Reuse on `ra == rb`):**
   Shipped `induce_lazy` and #2946 `induce_lazy_splice` unconditionally execute `settle_top!()` and `settle_bottom!()` (calling `take!()`, writing `prev = 0`, and tagging `BPAD`) *before* checking `ra == rb` — and then immediately call `give!(fa, fb)` on every tie (55.18% of all cuts on Wikidata).
   - **Theorem to prove and check:** On any tie (`ra == rb`, `bs != fb`), two live letters merge into one cell. Letting $S_A, S_B \in \{0, 1\}$ denote whether $A$ and $B$ are stream-born (`ENTRY`), exact slot conservation requires:
     - **SS ($S_A = 1, S_B = 1$, `'fresh`):** 1 `take!()`, 0 `give!()` (instead of 2 `take!()` + 1 `give!()`).
     - **SL ($S_A = 1, S_B = 0$):** reuse $B$'s dead bottom slot `fb` as `bs` directly — **0 `take!()`, 0 `give!()`**; at `'fresh`, `base[ts].ra`, `base[ts].other`, and `bb[fb].top` already hold the exact target values, leaving only 3 writes (`cw`, `bb[fb] = 0`, `BPAD[k_a] = TAG | fb`).
     - **LS ($S_A = 0, S_B = 1$):** reuse $A$'s dead top slot `fa` as `ts` directly — **0 `take!()`, 0 `give!()`**; at `'fresh`, `base[fa].ra`, `base[fa].other`, and `bb[bs].top` already hold the exact target values, leaving only 3 writes (`base[fa] = 0`, `cw`, `BPAD[k_b] = TAG | fa`).
     - **LL ($S_A = 0, S_B = 0$):** at `'fresh`, `base[ts].ra` already equals `ra`, saving the width store; `give!(fa, fb)` as usual.
     - **Phase-exit ties (non-`'fresh`):** dead-slot reuse (0 `take!()`, 0 `give!()`) still holds whenever a strict phase ends on a stream-born tie, **but** the surviving winner's slot memory holds stale `ra`/`other`/`top` fields and MUST be written.
   - **Constructive counterexample required:** Find minimal small-column witnesses where eliding the width/other/top stores on a phase-exit `SL` or `LS` tie corrupts output, proving the `'fresh`-vs-phase-exit boundary is tight.
   - **Census on 233 Wikidata blocks:** Count exact frequencies of `(SS, SL, LS, LL)` at `'fresh` vs phase-exit ties, exact `take!()` and `give!()` calls eliminated, slot stores eliminated, and `lz.peak` slot-pool reduction.

2. **PC-Level Spill & Overhead Attribution of `#2946` `induce_lazy_splice` + Cold-Path Register-Spill Elimination:**
   T92 (#2953) showed unmodified `induce_lazy` spends 33.00% Ir (36.88% Dr, 30.75% Dw) in stack spills and loop control (`12.34 Ir/cut` on `(%rsp)` alone). In `#2946` `induce_lazy_splice`, macro expansion inlines 6 copies of `take!()`, 6 stream readers, and 5 copies of `make_word!()` into one monolithic function with >24 live variables on 15-GPR x86-64.
   - **Measurement:** Perform exact PC-level Callgrind + `objdump -d` attribution of `#2946` `induce_lazy_splice` on the 24-block Wikidata slice to account for the full 95.21 vs 54.58 Ir/cell gap (`(%rsp)` spills, `take!/give!/settle`, stream reads, ties, strict phases, word construction).
   - **Mechanism:** Factor cold/auxiliary pool and stream state (`free, tnew, bnew, tend, bend, ti, kb, tby, first1, nt`) into a single `&mut LazyCold` state struct (1 GPR instead of ~10) with `#[cold] #[inline(never)]` slow-path helpers (and test cleanly outlined vs inline stream/pool/word boundaries), measuring exact spill instructions eliminated (`(%rsp)` reads/writes), `Ir`, `Dr`, `Dw`, `D1m`, `DLm`, `Bcm`, and paired container wall time.

### 2. Closest prior attempts and what changed

- **#2946 (`cells-phase-chain-splice`):** Eliminated interior slot relinks in strict same-winner phases (`lazy_splice` −13.94% Ir, 0.8816× container wall), but left all 15.14M ties using eager `settle_top!`/`settle_bottom!` + `give!(fa, fb)` and kept all pool/stream/word macros inlined in one 345-line function.
- **#2953 (`cells-phase-cut-attribution`):** Diagnosed the 33.00% spill/loop-control share in `induce_lazy` and hoisted `outer_b`/`outer_t` in dedicated T/B phase loops (`L3` −8.47% Ir), without attacking lazy tie-slot churn (`take!`/`give!`/`settle`) or outlining cold pool/stream state from `lazy_splice`.
- **Live sibling holds (strictly disjoint):** `grothendieckian-synthesis--cells-width1-tie-batching` (T95: batching consecutive width-1 ties into a zip) and `grothendieckian-synthesis--cells-step-outcome-lookahead` (T96: step-outcome lookahead / branchless selection). Neither addresses lazy tie-slot conservation for stream-born/mixed ties of arbitrary width nor cold-state register-spill elimination on `lazy_splice`. Our mechanisms compose cleanly with T95 and T96 without touching tie streaks, lookahead, packets, or `write_owned`.

### 3. Ablated arms (standalone probe crate, zero edits to `src/`)

1. `lazy_control`: verbatim `induce_lazy` from `src/cells_lazy_induce.rs` (via `#2946` harness).
2. `lazy_splice`: unchanged `#2946` `induce_lazy_splice` baseline (primary comparator).
3. `lazy_tie_conserve`: `lazy_splice` + exact zero-churn tie-slot conservation (deferred settlement & dead-slot reuse on `'fresh` and phase-exit ties), keeping the rest of `lazy_splice` unchanged.
4. `lazy_cold_split`: `lazy_splice` + register-spill / cold-path state separation only (no tie-slot conservation change), isolating the pure spill/codegen effect.
5. `lazy_tie_cold`: composed `lazy_tie_conserve` + `lazy_cold_split`.
6. `eager_splice_geo`: `#2946` eager phase-splice reference (54.58 Ir/cell), solely as the calibration floor showing how much of the lazy-vs-eager gap is closed.

### 4. Checks and frozen decision rule

- **Correctness (mandatory, zero failures allowed):**
  - Exhaustive small columns: every binary column $n \le 10$ (every primary $p \in [0, n)$, 18,434 cases) and every ternary column $n \le 7$ (every primary, 21,324 cases): byte-exact output via unmodified `write_owned` against direct LF walk AND **bit-for-bit identical arena bytes, rule records, cell count, and root `(word, len)`** against `lazy_control` and `lazy_splice`, plus `lz.peak <= lazy_splice.lz.peak` on every case.
  - Explicit constructive counterexample unit tests proving that (i) omitting stale-width/other/top stores on a phase-exit `SL` tie corrupts output, and (ii) omitting stale-width/other/top stores on a phase-exit `LS` tie corrupts output.
  - All 5 repository guard corpora (`text`, `runs`, `pattern`, `records`, `random`) — 100% byte-exact and rule/arena-identical.
  - All 431 blocks (including all 233 blocks $\ge 65{,}536$ rows) of pinned `bench/wikidata.json` (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) — 100% byte-exact and bit-for-bit identical arena/rules against `lazy_control` and `lazy_splice`.
- **Measurement (container-only, strictly separated from workstation i9 evidence):**
  - Full 233-block Wikidata census of tie categories (`SS`, `SL`, `LS`, `LL`, `'fresh` vs phase-exit), `take!()`/`give!()` calls eliminated, slot stores eliminated, and `lz.peak` reduction.
  - Deterministic Callgrind (`--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64`, `--collect-atstart=no --toggle-collect='*induce_*'`) on the exact same 24-block Wikidata slice (`every=10`, `min_rows=65536`, 2,979,262 cells) as `#2946`, plus PC-level `objdump -d` + `callgrind_annotate` spill attribution (`(%rsp)` reads/writes and function-size/spill counts).
  - Interleaved paired container wall timing across all 233 Wikidata blocks (alternating/rotated arm order, 7 rounds, median and `[min, max]` paired ratio vs `lazy_splice` and vs `lazy_control`; explicitly flagged as 2-vCPU Xeon container evidence, NOT workstation i9).
- **Frozen decision rule (evaluated against unchanged `#2946` `lazy_splice`):**
  - `CANDIDATE`: 0 exactness failures (bit-for-bit identical arena/rules/output), Callgrind induction `Ir` reduced by **≥ 5.0%** vs `lazy_splice` (or `Ir` reduced ≥ 3.0% with `Dr+Dw` reduced ≥ 8.0% and `Bcm` ≤ 1.03×), AND paired container induction wall median ratio **≤ 0.95×** vs `lazy_splice` across ≥ 6/7 rounds.
  - `MIXED / MARGINAL`: 0 exactness failures, real `Ir`/`Dr`/`Dw`/pool work removed, but `Ir` reduction < 5.0% or paired container wall ratio in `(0.95, 1.02)`.
  - `OBSTRUCTION / BOUNDARY`: 0 exactness failures, but added branch/call overhead yields `Ir > 1.00×` or container wall ratio `> 1.02×` vs `lazy_splice`.
- **Workstation i9 admission rule:** Do NOT queue any duplicate i9 comparison or modify `bench/workstation-queue.txt` in this investigation (standalone container-only research probe; `bench-cells-step-counters` and `bench-cells-birth-interning` are already queued, and `#2946` `lazy_splice` itself has not yet landed an i9 recipe). If an arm clears `CANDIDATE`, record the exact composed `lazy_splice` + winning-arm recommendation for a single combined B5-reviewed production/i9 follow-up.

### 5. Effort budget

One self-contained probe crate under `research/synthesis/cells-lazy-tie-conservation-spills/` plus `data/` tables, `findings.tsv`, frontier delta, and exact-head PR. Zero modifications to root `src/`, `Cargo.toml`, `bench/workstation-queue.txt`, T95/T96, packets, or `write_owned`. Bounded to one session (~1–2 hours).

---

## Results

Frozen registration committed at `69483c7a5e0e86cef8122008ccdd4605d73fb53c` before any census, disassembly, execution, or timing. All measurements below come from the final immutable probe crate in `research/synthesis/cells-lazy-tie-conservation-spills/` (`cargo clippy --release --all-targets -- -D warnings` clean; zero root `src/`, `Cargo.toml`, or `bench/workstation-queue.txt` edits).

### A. Exactness & Constructive Counterexamples (0 Failures)

Every arm in the crate (`19` lazy arms including baseline `lazy_splice` + `lazy_control`, plus `eager_splice_geo`) is verified **bit-for-bit identical** on rule records, inline arena bytes, cell count, and root `(word, len)`, byte-exact against direct LF walk through unmodified `write_owned`, and `lz.peak <= lazy_splice.lz.peak` (exact `lz.peak == lazy_splice.lz.peak` for all non-conserving arms):

- **Exhaustive small columns (`cargo test --release`):**
  - Every binary column $n \le 10$, every primary $p \in [0, n)$: **18,434 / 18,434** PASS.
  - Every ternary column $n \le 7$, every primary $p \in [0, n)$: **21,324 / 21,324** PASS.
- **Constructive counterexamples proving the `'fresh`-vs-phase-exit boundary is tight (`tests::constructive_counterexamples_phase_exit_stale_slots`):**
  - Minimal phase-exit `LS` stale-slot witness ($n = 4$ binary): `ll = [1, 1, 0, 0], p = 0`. A strict top-winner phase exits on a stream-born bottom tie (`LS`); omitting the `ra`/`other`/`bb[bs].top` writes on the reused slot `fa` (as in `'fresh` `LS`) corrupts output under `induce_lazy_weaker_phase_exit::<1>`.
  - Minimal phase-exit `SL` stale-slot witness ($n = 4$ binary): `ll = [1, 1, 0, 0], p = 2`. A strict bottom-winner phase exits on a stream-born top tie (`SL`); omitting the `ra`/`other`/`bb[fb].top` writes on the reused slot `fb` corrupts output under `induce_lazy_weaker_phase_exit::<2>`.
  - On the 233 real Wikidata blocks, **100.00%** of phase-exit `LS` ties (`593,189 / 593,189`) and **100.00%** of phase-exit `SL` ties (`255,218 / 255,218`) have stale winner slots, confirming these stores are unconditionally required on phase-exit ties.
- **Full corpus verification (`verify` subcommand, 0 failures across all 19 lazy arms):**
  - Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`): **431 / 431 blocks (27,447,503 cells)** PASS.
  - All 5 guard corpora: `text.bz2` (8 blocks, 3,004,816 cells), `runs.bz2` (1 block, 46,109 cells), `pattern.bz2` (6 blocks, 700,055 cells), `records.bz2` (3 blocks, 2,399,994 cells), `random.bz2` (3 blocks, 1,999,964 cells) — **21 / 21 blocks (8,150,938 cells)** PASS.

### B. 233-Block Wikidata Tie-Slot Conservation Census (`data/wikidata_233_tie_census.tsv`)

Across all 233 large Wikidata blocks ($\ge 65{,}536$ rows; `15,141,618` letters, `27,439,756` cells, `15,141,385` ties = `55.18%` of all cuts):

| Category | Count | Share of ties | `take!()` saved | `give!()` saved |
|---|---:|---:|---:|---:|
| `'fresh` `SS` (both stream-born) | 3,281,178 | 21.67% | 3,281,178 | 3,281,178 |
| `'fresh` `SL` ($A$ stream, $B$ slot) | 1,747,143 | 11.54% | 1,747,143 | 1,747,143 |
| `'fresh` `LS` ($A$ slot, $B$ stream) | 2,174,902 | 14.36% | 2,174,902 | 2,174,902 |
| `'fresh` `LL` (both slot-born) | 5,564,900 | 36.75% | 0 | 0 |
| **Subtotal `'fresh` ties** | **12,768,123** | **84.33%** | **7,203,223** | **7,203,223** |
| Phase-exit `top_LS` (100% stale) | 593,189 | 3.92% | 593,189 | 593,189 |
| Phase-exit `top_LL` | 916,715 | 6.05% | 0 | 0 |
| Phase-exit `bot_SL` (100% stale) | 255,218 | 1.69% | 255,218 | 255,218 |
| Phase-exit `bot_LL` | 608,140 | 4.02% | 0 | 0 |
| **Subtotal phase-exit ties** | **2,373,262** | **15.67%** | **848,407** | **848,407** |
| **Total ties** | **15,141,385** | **100.00%** | **8,051,630** | **8,051,630** |

- **Pool churn eliminated:**
  - `take!()` calls: `15,141,618` (baseline `lazy_splice`) → `7,938,395` (`−47.57%`, `'fresh`-only) → `7,089,988` (`−53.18%`, `'fresh` + phase-exit).
  - `give!()` calls: `15,141,385` → `7,938,162` (`−47.57%`) → `7,089,755` (`−53.18%`).
- **Peak pool (`lz.peak`) summed across 233 blocks:** `4,803,894` (max `28,392`) → `4,803,818` (`−0.00%`) → `4,803,685` (`−0.00%`). Peak pool occupancy is governed by strict-phase high-water marks when the freelist is already empty; tie conservation therefore saves **freelist churn and write misses (`D1mw −10.2%..−10.4%`, `DLmw −4.9%..−5.1%`)**, not peak memory footprint.

### C. PC-Level Spill Attribution & System V Leaf-Function ABI Obstruction (`data/spill_attribution.tsv`)

Exact PC-level Callgrind (`--dump-instr=yes`, 100.0% matched to `objdump -d`) on unchanged `#2946` `induce_lazy_splice` (24 Wikidata blocks, `2,979,262` cells):

- **Baseline `induce_lazy_splice` (`95.21 Ir/c`, `974` insns, `283` static `(%rsp)` refs, `1,240`-byte stack frame = 1 KiB `nt` + 216 B spill slots, `1` cold `panic_bounds_check` call, 0 in-loop calls):**
  - Scalar `(%rsp)` register spills alone account for **`19.97 Ir/cell` (`20.97%` of all `Ir`), `58.99%` of all `Dr`, and `50.19%` of all `Dw`** (`nt[c]` indexed stack loads add another `1.11 Ir/cell`).
  - Top spilled locals: `free` (`2.22/c`), `left` (`2.10/c`), `aw` (`2.06/c`), `rp` (`1.86/c`), `top` (`1.41/c`), `kb` (`1.39/c`), `bs` (`1.28/c`), `bb` (`1.13/c`), `ti` (`1.11/c`).
- **Obstruction #1 — System V x86-64 Leaf-Function ABI Wall (`lazy_v3_coldbump`, `lazy_cold_split`, `lazy_regime_split`):**
  - Outlining even a single 0.3%-taken, by-value `#[cold] #[inline(never)] fn take_bump_val` (`calls: 1 -> 7`) inside leaf `induce_lazy_splice` forces LLVM to spill/reload across the 9 caller-saved GPRs and regresses **`Ir +9.04%` (`95.21 -> 103.81 Ir/c`), `Dr +6.22%`, `Dw +11.24%`**.
  - Passing `&mut LazyCold` (`lazy_cold_split` / `lazy_regime_split`) is worse still: **`Ir +14.01%..+18.41%`, `Dr +32.60%..+45.71%`, `Dw +47.41%..+50.22%`**.
  - **Architectural rule established:** Every viable optimization to `induce_lazy_splice` MUST remain a **100%-leaf function** (`0` in-loop `call` instructions).

### D. Deterministic Callgrind Ablation (`data/callgrind_24blocks_l2.tsv`)

Measured on the exact `#2946` 24-block Wikidata slice (`every=10`, `min_rows=65536`, `2,979,262` cells; `--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 --collect-atstart=no --toggle-collect='*induce_*'`):

| Arm | `Ir/cell` | `Ir` vs splice | `Dr` vs splice | `Dw` vs splice | `D1mw` vs splice | `DLmw` vs splice | `Bcm` vs splice | Static `insns`/`rsp`/`calls` | Dynamic `spill Ir/c` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `eager_splice_geo` (floor) | 54.58 | 0.5733× | 0.7022× | 0.4855× | 0.8056× | 0.8922× | 0.4689× | 492 / 98 / 0 | — |
| `lazy_control` (shipped) | 110.63 | 1.1620× | 1.1673× | 1.1258× | 1.0874× | 1.0456× | 0.9737× | 571 / 145 / 1 | — |
| **`lazy_splice` (`#2946` base)** | **95.21** | **1.0000×** | **1.0000×** | **1.0000×** | **1.0000×** | **1.0000×** | **1.0000×** | **974 / 283 / 1** | **19.97 (20.97%)** |
| `lazy_tie_fresh` | 96.73 | 1.0160× | 1.0903× | 0.9737× | 0.8982× | 0.9515× | 1.2807× | 1198 / 371 / 1 | — |
| `lazy_tie_conserve` | 97.62 | 1.0254× | 1.0938× | 0.8855× | 0.8961× | 0.9497× | 1.2270× | 1208 / 325 / 1 | — |
| `lazy_cold_split` (`&mut`) | 112.73 | 1.1841× | 1.3260× | 1.5022× | 1.0032× | 1.0012× | 0.9973× | 783 / 259 / 6 | — |
| `lazy_regime_split` (`&mut`) | 108.54 | 1.1401× | 1.4571× | 1.4741× | 1.0065× | 1.0029× | 1.0224× | 384 / 131 / 3 | — |
| `lazy_tie_cold` (`&mut`) | 101.83 | 1.0696× | 1.3312× | 1.3372× | 0.9040× | 0.9543× | 1.0864× | 376 / 112 / 2 | — |
| `lazy_tie_full_cold` (`&mut`) | 102.85 | 1.0803× | 1.2843× | 1.2717× | 0.9015× | 0.9524× | 1.0570× | 376 / 112 / 2 | — |
| `lazy_v3_coldbump` (by-val) | 103.81 | 1.0904× | 1.0622× | 1.1124× | 1.0005× | 1.0001× | 0.9962× | 1038 / 308 / 7 | — |
| `lazy_v3_tie_fresh` (by-val) | 102.84 | 1.0802× | 1.0725× | 1.0778× | 0.8983× | 0.9516× | 1.2703× | 1271 / 427 / 8 | — |
| `lazy_v3_tie_full` (by-val) | 100.98 | 1.0606× | 1.1403× | 1.0482× | 0.8965× | 0.9499× | 1.2718× | 1254 / 380 / 6 | — |
| `lazy_v3_regime_only` (by-val) | 107.18 | 1.1258× | 1.4104× | 1.3162× | 1.0069× | 1.0033× | 0.9988× | 418 / 163 / 4 | — |
| `lazy_v3_regime_tie` (by-val) | 102.64 | 1.0781× | 1.2444× | 1.2988× | 0.9037× | 0.9543× | 1.0759× | 388 / 126 / 3 | — |
| `lazy_v3_regime_tie_full` | 106.48 | 1.1184× | 1.2588× | 1.3044× | 0.9015× | 0.9522× | 1.0614× | 388 / 126 / 3 | — |
| `lazy_v4_jt_only` (leaf) | 86.98 | 0.9136× | 1.0962× | 0.9909× | 1.0000× | 1.0000× | 0.9908× | 905 / 256 / 1 | 21.69 (24.94%) |
| **`lazy_v4_leaf_clean` (leaf)** | **87.26** | **0.9165×** | **0.9385×** | **0.9621×** | **1.0001×** | **1.0000×** | **0.9988×** | **795 / 194 / 1** | **18.13 (20.78%)** |
| `lazy_v4_leaf_clean_v2` (packed) | 90.49 | 0.9505× | 1.1124× | 1.0055× | 1.0001× | 1.0000× | 0.9766× | 852 / 215 / 1 | 22.25 (24.59%) |
| `lazy_v4_leaf_tie_sl_ls` (leaf) | 92.13 | 0.9677× | 1.1117× | 1.0317× | 0.9005× | 0.9531× | 1.0260× | 866 / 256 / 1 | 23.69 (25.71%) |
| **`lazy_v4_leaf_tie_fresh` (leaf)** | **86.21** | **0.9056×** | **0.9837×** | **0.8722×** | **0.8982×** | **0.9510×** | **1.0753×** | **914 / 270 / 1** | **19.31 (22.39%)** |
| `lazy_v4_leaf_tie_full` (leaf) | 94.70 | 0.9947× | 1.0644× | 0.9581× | 0.8962× | 0.9494× | 1.0602× | 1017 / 285 / 1 | 22.46 (23.72%) |

Key mechanistic ablations visible in the table:
1. **`lazy_v4_jt_only` vs `lazy_v4_leaf_clean`:** Jump-threading `read_top_jt`/`read_bottom_jt` (eliminating the `if s != 0` join) alone cuts `Ir` by `−8.64%` (`95.21 -> 86.98 Ir/c`), but raises `Dr` (`+9.62%`) and dynamic spills (`19.97 -> 21.69/c`). Composing it with deduplicated phase-exit readers (1 per direction instead of 2), lockstep `tnew + SLOT > tend`, and hoisting tie slot writes + `give!` before a single shared `make_word_body!` (`lazy_v4_leaf_clean`) cuts static spills by **`−89` (`283 -> 194`)**, dynamic spills by **`−9.2%` (`19.97 -> 18.13/c`)**, `Dr` by **`−6.15%`**, `Dw` by **`−3.79%`**, and `Ir` by **`−8.35%`** (`−21.12%` vs shipped `induce_lazy`), with `Bcm` unchanged (`0.9988×`).
2. **Packed pool (`lazy_v4_leaf_clean_v2`) backfires:** Bit-packing `pool_new = tnew | (bnew << 32)` to save 1 GPR adds shift/mask live ranges that increase spills (`18.13 -> 22.25/c`) and `Ir` (`87.26 -> 90.49 Ir/c`).
3. **Tie-slot conservation branch-history cliff (`lazy_tie_fresh` vs `lazy_v4_leaf_tie_fresh`):** Placing `make_word!` before dispatching `(a_entry, b_entry)` (`lazy_tie_fresh`) destroys global branch-history correlation with `read_top`/`read_bottom` (`e & TAG`), spiking `Bcm` by `+28.07%` (`+416.6K`). Hoisting the tie `SS`/`SL`/`LS`/`LL` dispatch *before* a single shared `make_word_body!` (`lazy_v4_leaf_tie_fresh`) cuts the `Bcm` penalty nearly 4× (`+28.07% -> +7.53%`) while achieving **`86.21 Ir/c` (`−9.45% Ir`), `Dw −12.78%`, `D1mw −10.18%`, `DLmw −4.90%`**.

### E. Interleaved Paired Container Wall Timing (`data/container_bench_233blocks.tsv`)

**Environment note:** Measured in this **2-vCPU Xeon container** across all 233 Wikidata blocks (`27,439,756` cells, 7 rotated/alternating rounds, induction-only `induce_ns`). **Container-only evidence; NOT physical i9-10900K measurements.**

| Arm | Median ms `[min, max]` | Paired ratio vs `lazy_splice` | Wins vs `lazy_splice` | Ratio vs shipped `lazy_control` |
|---|---:|---:|---:|---:|
| `eager_splice_geo` (floor) | 309.56 `[293.51, 312.90]` | 0.5848× `[0.5582, 0.5913]` | 7/7 | 0.5377× |
| `lazy_control` (shipped) | 575.76 `[565.10, 601.91]` | 1.0974× `[1.0497, 1.1417]` | 0/7 | 1.0000× |
| **`lazy_splice` (`#2946` base)** | **527.20 `[517.89, 560.52]`** | **1.0000×** | — | **0.9157×** |
| `lazy_v4_jt_only` | 524.07 `[511.62, 561.45]` | 0.9970× `[0.9772, 1.0034]` | 5/7 | 0.9102× |
| **`lazy_v4_leaf_clean`** | **510.64 `[500.30, 539.27]`** | **0.9621× `[0.9513, 1.0003]`** | **6/7** | **0.8869×** |
| **`lazy_v4_leaf_tie_fresh`** | **513.00 `[502.07, 563.42]`** | **0.9707× `[0.9103, 1.0687]`** | **5/7** | **0.8910×** |
| `lazy_v4_leaf_tie_sl_ls` | 545.75 `[536.89, 565.78]` | 1.0396× `[0.9959, 1.0582]` | 1/7 | 0.9479× |
| `lazy_v4_leaf_tie_full` | 545.10 `[530.83, 556.25]` | 1.0316× `[0.9924, 1.0428]` | 1/7 | 0.9467× |

*(An earlier quiet 7-round run of the identical `lazy_v4_leaf_clean` codegen scored `0.9586× [0.9460, 0.9926]` (7/7 wins), giving 13/14 wins across two independent 7-round runs.)*

### F. Strict Frozen-Rule Verdict

Applying the frozen decision rule from `69483c7a` verbatim against unchanged `#2946` `lazy_splice`:

1. **Cold-path outlining (`lazy_cold_split`, `lazy_regime_split`, `lazy_v3_coldbump`, `lazy_v3_regime_*`):** **`OBSTRUCTION / BOUNDARY`**. Breaking leaf status (`0 -> >=1` in-loop calls) destroys x86-64 register allocation (`Ir +9.04%..+18.41%`, `Dw +11.24%..+50.22%`).
2. **Naive & full tie-slot conservation (`lazy_tie_fresh`, `lazy_tie_conserve`, `lazy_v4_leaf_tie_sl_ls`, `lazy_v4_leaf_tie_full`):** **`OBSTRUCTION / BOUNDARY`**. Eliminates `47.6%–53.2%` of pool `take!`/`give!` churn and `−10.0%..−10.4% D1mw` / `−4.7%..−5.1% DLmw`, yet loses on `Ir` or container wall (`1.032×–1.040×`) because the extra `ENTRY`-tag dispatch increases register spills (`+2.5..+3.7` spills/c) and branch mispredicts (`+2.6%..+28.1% Bcm`) on single-core execution where L1 freelist pops are cheap.
3. **100%-leaf CFG/spill cleanup (`lazy_v4_leaf_clean`) & 100%-leaf `'fresh` tie conservation (`lazy_v4_leaf_tie_fresh`):** **`MIXED / MARGINAL`** (just shy of the frozen `<= 0.95×` container wall `CANDIDATE` bar):
   - `lazy_v4_leaf_clean` clears the Callgrind `Ir` bar cleanly (**`−8.35% Ir`**, `−6.15% Dr`, `−3.79% Dw`, `0.9988× Bcm`, `−89` static spills, `−9.2%` dynamic spills) and beats `lazy_splice` in 6/7 rounds (**`0.9621×`** median, `0.8869×` vs shipped `induce_lazy`), missing the `0.95×` container-wall bar by `0.012×`. Because it requires zero unsafe-invariant changes, preserves `lz.peak` identically, and cuts `−21.12% Ir` vs shipped `induce_lazy`, it is the cleanest zero-risk companion cleanup to fold into `#2946` `lazy_splice` when `#2946` is promoted to a single combined production/i9 B5 follow-up.
   - `lazy_v4_leaf_tie_fresh` achieves the lowest `Ir` (`−9.45%`), `Dw` (`−12.78%`), and write misses (`D1mw −10.18%`, `DLmw −4.90%`) at `0.9707×` (5/7) container wall; its `−4.9% DLmw` write-miss savings may matter more under 8–10 worker LLC contention on physical i9, making it worth testing as a third arm only if a combined lazy-splice i9 recipe is queued later.
- **Workstation queue:** Untouched (per frozen i9 admission rule; zero duplicate i9 runs queued).

### G. Reproduction Commands

```bash
cd research/synthesis/cells-lazy-tie-conservation-spills
cargo clippy --release --all-targets -- -D warnings
cargo test --release
cargo build --release

# 1. Census + full verification (substitute path to pinned wikidata.bz2, sha256 82f65ace...):
./target/release/cells-lazy-tie-conservation-spills census /path/to/wikidata.bz2 65536 data/wikidata_233_tie_census.tsv
./target/release/cells-lazy-tie-conservation-spills verify /path/to/wikidata.bz2 1

# 2. 7-round interleaved paired container bench:
./target/release/cells-lazy-tie-conservation-spills bench /path/to/wikidata.bz2 7 65536

# 3. Deterministic Callgrind on the 24-block Wikidata slice (every=10, min_rows=65536):
for arm in lazy_splice lazy_v4_jt_only lazy_v4_leaf_clean lazy_v4_leaf_tie_fresh lazy_v4_leaf_tie_full; do
  valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes --dump-instr=yes \
    --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 \
    --collect-atstart=no --toggle-collect="*induce_*" \
    ./target/release/cells-lazy-tie-conservation-spills callgrind-target "$arm" /path/to/wikidata.bz2 10 65536
done
```

