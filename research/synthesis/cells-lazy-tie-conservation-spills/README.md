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
