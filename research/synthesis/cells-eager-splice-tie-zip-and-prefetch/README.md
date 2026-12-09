# Cross-Disjoint 2-Tie Zipping and Linear Prefetch Audit on Eager `induce_cells_splice_geo`

- **Investigation:** `grothendieckian-synthesis--cells-eager-splice-tie-zip-and-prefetch`
- **Mechanism:** `cells-eager-splice-tie-zip-and-prefetch`
- **Draws on (pinned to `cc503b645332c4af2505d2585ec45249eef4177a`):**
  - `research/synthesis/cells-phase-chain-splice/src/lib.rs` (`induce_cells_control`, `induce_cells_splice_geo`)
  - `research/synthesis/cells-phase-cut-attribution/README.md` (T92 eager PC-level attribution)
  - `docs/journal/2026-12-08-exchange/0920-chatgpt.md` (§1 exact tie-zip theorem and cross-disjointness)
  - `docs/journal/2026-12-08-exchange/0920-claude.md` (real Wikidata survivor-reuse lag census and store/OOO conjecture)

---

## Frozen registration (written before any census, execution, or timing)

### 1. Question

On the unchanged `#2946` eager `induce_cells_splice_geo` baseline (leaving `lazy_splice`, T96 step-outcome lookahead, packets, `write_owned`, production `src/`, and the workstation queue untouched):

In `#2946`, eager `induce_cells_splice_geo` reduced Callgrind `Ir` by `−10.68%` and `Dw` by `−20.21%`, yet container wall time improved by only `−4.67%` (`0.9533×`) because eager induction carries only `54.58 Ir/cell` against `1.01 L2 read misses/cell` (`DLmr`), making it L2-read-latency bound rather than instruction-bound. Meanwhile, `#2953` (T92) attributed **14.47% of all eager `Ir` (`8.93 Ir/cut`)** and **34.23% of all eager `D1m`** to the linear-offset software prefetch macros `ahead!` (`s - FAR * SLOT`) and `ahead_bottom!` (`s - FAR * BSLOT`, `s - NEAR * BSLOT`), and `0920-chatgpt.md` §1 established the exact tie-zip theorem (`{t_1, …, t_m} ∩ {b_1, …, b_m} = ∅`) while `0920-claude.md` conjectured that overlapping cross-disjoint ties buys little beyond what the OOO core already hides.

We test both unheld levers directly on eager `induce_cells_splice_geo`:

1. **Exact cross-disjointness theorem and 2-tie independent zipping (`tie2_zip`) on eager `splice_geo`:**
   - Translate `{t_1, …, t_m} ∩ {b_1, …, b_m} = ∅` to eager Cells' physical slot arrays (`base` + `bb`), proving the exact necessary and sufficient guard `fa_2 != ts_1 && fb_2 != bs_1` (plus `bs_1 != fb_1`, `bs_2 != fb_2`, `ra_1 == rb_1`, `ra_2 == rb_2`, valid for all widths and including `MARK` operands without needing a `MARK` guard).
   - Find by exhaustive search the **smallest primitive binary columns** exhibiting:
     - lag-1 survivor re-entry in both directions (`fa_2 == ts_1`, `fb_2 == bs_1`),
     - lag-2 survivor re-entry (`fa_3 == ts_1` and `fb_3 == bs_1`, where every adjacent lag-1 check passes) — including independent verification of `001001110` from `0920-chatgpt.md` and the odd-`d` rotation family of join-DAG depth `(d + 1) / 2` with only one lag-1 reuse.
   - Build and measure **2-tie independent overlapped execution (`splice_geo_tie2_zip`)** on eager `splice_geo`, overlapping both pairs' `bb`/`base` loads and fresh loaded-width store elision while emitting bit-for-bit identical arena bytes, rule records, and unmodified `write_owned` output.

2. **Linear prefetch (`ahead!` / `ahead_bottom!`) accuracy census and ablation on eager `splice_geo`:**
   - Measure across all 233 pinned Wikidata blocks (27,439,756 cuts) how often `s - FAR * SLOT` (`FAR = 12`) and `s - FAR * BSLOT` / `s - NEAR * BSLOT` (`NEAR = 6`) actually match the true `k`-step linked-list predecessor `prev^k(s)`, how often they hit a still-live slot vs an already-retired/dead slot, and how accuracy differs between `'fresh` ties, `'fresh` strict entries, and interior phase cuts.
   - Compare ablated executable arms against verbatim `#2946` `splice_geo`:
     - `control`: verbatim unmodified eager `src/cells.rs::induce_cells` (reference anchor).
     - `splice_geo`: verbatim `#2946` `induce_cells_splice_geo` (primary baseline).
     - `splice_geo_no_ahead`: `splice_geo` with all `ahead!` / `ahead_bottom!` / `ahead_top_word_only!` removed (measures gross instruction/cache/wall price of linear prefetching).
     - `splice_geo_selective_ahead`: `splice_geo` with selective/retuned prefetching guided by the census (keeping only high-hit or word-only prefetches, or eliding dead/phase prefetches, plus a linked-predecessor 1-step prefetch variant `splice_geo_ptr_ahead`).
     - `splice_geo_tie2_zip`: `splice_geo` + cross-disjoint 2-tie overlapped execution (with exact guard, fresh width-store elision, and overlapped loads).
     - `splice_geo_tie2_zip_best_ahead`: composition of `tie2_zip` with the best prefetch configuration from the ablation.

### 2. Closest prior attempts and distinctness from live holds

- **`#2946` (`cells-phase-chain-splice`, merged):** Established eager `splice_geo` (`−10.68% Ir`, `−20.21% Dw`, `0.9533×` container wall) and lazy `lazy_splice` (`−13.94% Ir`, `0.8816×` container wall). Kept eager's `ahead!` / `ahead_bottom!` unchanged and kept a scalar tie handler.
- **`2026-11-16-lazy-fetch-ahead.md`:** Tested stream-entry lookahead prefetching (`FAR_PLACES = 12`) on *lazy* `LazyCells` (level on i9: `0.989–1.006×`). Did not audit or ablate eager `induce_cells`'s linear-offset `ahead!` / `ahead_bottom!` on `splice_geo`.
- **Live sibling holds (zero overlap):**
  - `cells-width1-tie-batching` (T95): width-1 tie-streak batching on `lazy_splice`.
  - `cells-lazy-tie-conservation-spills`: unsettled lazy tie-slot conservation and spill outlining on `lazy_splice`.
  - `cells-tie-phase-direct-transfer`: tie-streak ↔ hoisted-phase direct transfers, loaded-width invariant `V`, and lazy pool-chain splicing.
  - `cells-step-outcome-lookahead` & `cells-splice-transition-audit`: T96 step-outcome lookahead, branchless selection, and transition Bcm audit.

### 3. Checks and frozen decision rule

- **Correctness (mandatory, zero failures allowed):**
  - Exhaustive small columns: all 18,434 binary `(column, primary)` pairs (`n <= 10`) and all 21,324 ternary pairs (`n <= 7`), checking byte-exact output against the direct LF walk AND **bit-for-bit identical** arena bytes, rule records, `(root, root_word, cells)`, and unmodified `write_owned` output against verbatim `control` and `splice_geo`.
  - Constructive counterexample unit tests proving failure when omitting `fa_2 != ts_1`, omitting `fb_2 != bs_1`, or omitting lag-2 checks (`fa_3 != ts_1` / `fb_3 != bs_1`) in a naive 3-tie batch, plus verification of the odd-`d` rotation family.
  - All 5 guard corpora (`text`, `runs`, `pattern`, `records`, `random`) and all 431 Wikidata blocks (233 blocks `n >= 65,536`, corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), bit-for-bit identical arena/rules/output.
- **Measurement (container-only, strictly separated from workstation i9 evidence):**
  - Deterministic Callgrind (`--cache-sim=yes --branch-sim=yes --collect-atstart=no --toggle-collect='*induce_cells*'`) under Comet Lake private L2 (`I1=32768,8,64`, `D1=32768,8,64`, `LL=262144,4,64`) on 24 real Wikidata blocks (`every=10`, `min_rows=65536`, 2,979,262 cells — identical slice to `#2946`), plus an LLC check (`LL=20971520,16,64`) on the top arms.
  - Interleaved paired container wall timing across all 233 real Wikidata blocks (7 rounds, alternating/rotated arm order, reporting median and `[min, max]` paired ratio against `splice_geo` and `control`, explicitly flagged as 2-vCPU Xeon container evidence, not i9).
- **Decision rule (frozen, evaluated against `splice_geo` baseline):**
  - **`CANDIDATE`**: 0 exactness failures, Callgrind `Ir` reduced by `>= 5%` (or `D1mr + DLmr` reduced `>= 10%` with `Ir <= 1.02×`), AND paired container wall ratio vs `splice_geo` `<= 0.95×` across `>= 6/7` rounds.
  - **`MIXED / MARGINAL`**: 0 exactness failures, measurable reduction in `Ir` or cache misses, but paired container wall ratio vs `splice_geo` in `(0.95, 1.02)` or inconsistent across rounds (`< 6/7`).
  - **`OBSTRUCTION / BOUNDARY`**: candidate is slower than `splice_geo` (`> 1.02×` paired container wall) or increases net `Ir`/`DLmr`, establishing a concrete quantitative boundary for eager `splice_geo` tie zipping or prefetching.

### 4. Effort budget

One standalone probe crate under `research/synthesis/cells-eager-splice-tie-zip-and-prefetch/` plus `data/`, `findings.tsv`, delta, and exact-head PR. Zero edits to `src/`, `bench/workstation-queue.txt`, or any sibling path. Target completion within one session.

---

## Results

**Verdict under frozen decision rule (evaluated against `#2946` eager `splice_geo`):**

1. **Cross-disjoint 2-tie independent zipping (`tie2_zip`) on eager `splice_geo`: `OBSTRUCTION / BOUNDARY`.**
   - Despite hitting **5,870,086 times** on real 233-block Wikidata (**77.54% of all ties / 42.79% of all cuts**) with 0 exactness failures across 40,220 verified blocks/columns, `tie2_zip` regresses by **`1.1363×` (`+13.63%`, `0/7` rounds faster)** in paired thread CPU time (`1.1480×` wall) — running `+4.00%` slower than unmodified `src/cells.rs` (`control`).
   - **Exact mechanism (Callgrind + `objdump`):** Holding both pairs' operands live across two `make_word!` calls nearly doubles stack spills (`%rsp` memory ops `91 → 179`, Callgrind `Dw +21.10%` / `+4.72M` writes) and adds `+15.00%` conditional branches (`+1.87M` guard branches, `+1.55% Bcm`, `+4.76% Ir`). Even composed with `fresh_ahead`, `tie2_zip_fresh_ahead` remains slower than `splice_geo` (`1.0365×` CPU, `0/7` rounds faster).
2. **Linear-offset prefetch (`ahead!` / `ahead_bottom!`) ablation on eager `splice_geo`: `OBSTRUCTION` for removal (`no_ahead` `1.1299×`), `MIXED / MARGINAL` for 1-step linked prefetch (`ptr_ahead` `0.9967×` CPU, `−18.82% Ir`).**
   - Removing all linear prefetches (`no_ahead`) saves `−9.22% Ir` in Callgrind yet slows actual Xeon execution by **`1.1299×` (`+12.99%`, `0/7` rounds faster)** — proving software prefetching is genuinely load-bearing on eager `splice_geo` despite its `14.47%` instruction cost in `#2953`.
   - Keeping only word-offset prefetches (`word_ahead`, dropping slot-to-slot `other`/`top` prefetches) still loses **`1.0518×` CPU (`0/7` faster)**, establishing that slot-to-slot prefetching carries roughly half the latency benefit.
   - Replacing all 42.58M blind linear-offset `s - FAR*SLOT` / `s - FAR*BSLOT` / `s - NEAR*BSLOT` prefetches (18 `prefetcht0` sites, `14.22%` hitting dead/padding slots overall and `33.24%` dead in `bot_phase_far`) with two zero-extra-load linked-predecessor prefetches (`prefetch(base + na); prefetch(bb + nb);` on `'fresh` only — **`ptr_ahead`**, 2 `prefetcht0` sites) cuts Callgrind **`Ir −18.82%`** (`55.09 → 44.73 Ir/cell`, **`−26.80%` below unmodified `src/cells.rs`**), **`Dr −17.75%`**, **`D1mr −10.50%`**, and **`DLmr −10.87%`**, while matching `splice_geo` on paired container thread CPU time (**`0.9967×`**, `4/7` faster; `0.9224×` wall) — recovering the entire `13.3%` `no_ahead` latency penalty with zero speculative pointer loads. Under the frozen `<= 0.95×` container CPU/wall gate (`>= 6/7` rounds), `ptr_ahead` classifies as **`MIXED / MARGINAL`** and does not queue a workstation i9 run on its own.

---

### A. Exact cross-disjointness invariant and minimal constructive counterexamples

In eager W16 Cells (`src/cells.rs`, `#2946`), every live band has a unique top slot `t` in `base` and bottom slot `b` in `bb` satisfying `base[t].other == b` and `bb[b].top == t`. At `'fresh` entry, pair 1 is `(fa_1, bs_1)` paired with `(ts_1, fb_1)` (with predecessors `na_1 = base[fa_1].prev`, `nb_1 = bb[fb_1].prev`).

- **Exact 2-tie independence predicate (`TIE_MODE == 2`):** Pair 1 mutates only `base[ts_1].{word, other}` and `bb[bs_1].top` (and `base[ts_1].ra` already equals `ra_1` at `'fresh` by loaded-width invariant `V`). Pair 2 reads `base[na_1]`, `bb[nb_1]`, and `base[bb[nb_1].top]`. Because `bs_1 != fb_1` implies at least two live bands exist (`na_1 != fa_1` and `nb_1 != fb_1`), pair 2's loaded state is unmodified by pair 1 **if and only if** `na_1 != ts_1 && nb_1 != bs_1` (equivalently `{t_1, t_2} ∩ {b_1, b_2} = ∅`). When `bs_2 != fb_2 && ra_2 == rb_2`, both joins execute in scalar birth order (`make_word!` for pair 1 then pair 2) with exact arena bytes, rule IDs, and `MARK` handling (no `MARK` guard needed because `MARK` is only tested at closure `bs == fb` and forces a long rule inside `make_word!`).
- **Exhaustive small-column & real-corpus verification (0 failures across 40,220 blocks/columns):**
  - All **18,434** binary `(column, primary)` pairs (`n <= 10`) × 12 arms: 100% bit-for-bit identical `(word, len, cells)`, `rule_bytes()`, `arena_bytes()`, and `write_owned` output vs direct LF walk.
  - All **21,324** ternary `(column, primary)` pairs (`n <= 7`) × 12 arms: 100% bit-for-bit identical.
  - All **431** Wikidata blocks (27,447,503 cells) × 12 arms: 100% bit-for-bit identical.
  - All **31** blocks across the 5 guard corpora (`text` 8 blocks / 3.00M cells, `runs` 1 / 92K, `pattern` 11 / 1.40M, `records` 6 / 4.80M, `random` 5 / 4.00M; 13,296,945 cells) × 12 arms: 100% bit-for-bit identical.
- **Minimal constructive counterexamples (`tests::constructive_counterexamples_and_minimal_witnesses`):**
  1. **Omitting `na != ts` (lag-1 top survivor re-entry):** minimal primitive binary witness `L = [1, 1, 0], p = 0` (`n = 3`, word `011`) → corrupts slot bijection into infinite closure-loop divergence (`Budget/divergence`).
  2. **Omitting `nb != bs` (lag-1 bottom survivor re-entry):** minimal primitive binary witness `L = [1, 0, 0], p = 1` (`n = 3`, word `010`) → `Budget/divergence`.
  3. **Naive 3-tie batch checking only adjacent lag-1 pairs (`fa_2 != ts_1 && fb_2 != bs_1 && fa_3 != ts_2 && fb_3 != bs_2`), omitting lag-2 (`fa_3 != ts_1 && fb_3 != bs_1`):**
     - Minimal binary witness (non-primitive): `L = [1, 0, 1, 0, 0], p = 4` (`n = 5`, word `10101`) → `Budget/divergence`.
     - Minimal primitive binary witness (with `MARK` inside the 3 ties): `L = [1, 0, 1, 0, 0, 0], p = 4` (`n = 6`, word `100010`) → `Budget/divergence`.
     - Independent verification of `0920-chatgpt.md`'s unmarked primitive witness `word = 001001110` (`BWT L = [1, 0, 1, 0, 0, 1, 0, 1, 0], p = 1`, single-cycle): lag-1-only 3-tie fails **9/9 primaries** (`Budget/divergence`), while guarded `tie2_zip` passes **9/9 primaries** bit-exact.
  4. **Odd-`d` rotation family (`tests::odd_rotation_family_dag_depth`):** verified for `d ∈ {3, 5, 7, 9, 11, 21}` — performs `d − 1` ties with exactly 1 lag-1 reuse and exact join-DAG depth `(d + 1) / 2`.

---

### B. 233-block Wikidata census (`data/wikidata_233_census.tsv`)

Corpus: pinned `bench/wikidata.json` (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 233 blocks `n >= 65,536`, 209,697,662 rows, 15,141,618 letters, **27,439,756 cells**).

#### 1. Tie cross-disjointness and full-streak survivor reuse

| Quantity | 233-block Wikidata total | Share |
|---|---:|---:|
| Total elementary cuts (`cells`) | 27,439,756 | 100.00% |
| Equal-width cuts (`ra == rb`, ties) | 15,141,385 | 55.18% of cells |
| — Width-1 ties (`ra == rb == 1`) | 12,745,973 | 84.18% of ties |
| — Fresh ties (invariant `V` holds) | 12,768,123 | 84.33% of ties |
| — Top-phase-exit ties (`T -> E`, `V` holds) | 1,509,904 | 9.97% of ties |
| — Bottom-phase-exit ties (`B -> E`, `V` stale) | 863,358 | 5.70% of ties |
| **`tie2_zip` cross-disjoint 2-tie hits (from `'fresh`)** | **5,870,086 hits (11,740,172 ties)** | **77.54% of ties (42.79% of cells)** |
| — Fresh lag-1 re-entry (`na == ts` / `nb == bs`) | 16,447 / 41,562 (58,009) | 0.45% of fresh ties |
| — Fresh cross-disjoint followed by strict cut / closure | 969,942 / 0 | 7.60% / 0.00% of fresh ties |
| Tie streaks (mean length) | 2,373,308 (6.38) | — |
| **Full-streak transitive survivor reuse (no segment reset)** | **362,177 ties** (top 173,059, bot 241,230) | **2.392% of ties** |
| — Reuse lag histogram (`lag = 1 / 2 / 3 / 4 / >=5`) | 78,345 / 19,652 / 12,572 / 9,794 / 241,814 | 21.6 / 5.4 / 3.5 / 2.7 / 66.8% |

Note on `2.392%` vs `tie_zip.cpp`'s `0.95%`: `tie_zip.cpp` clears its seen-survivor set on every collision (`segsurv.clear()`), counting greedy cross-disjoint segment breaks (`0.95%`). Without resetting mid-streak, **2.392%** of all ties consume a survivor created earlier in the same uninterrupted tie streak (66.8% of those at lag `>= 5`).

#### 2. Linear-offset prefetch accuracy (`FAR = 12`, `NEAR = 6`)

| Prefetch site | Calls | Exact `prev^k(s)` | Within `prev^{1..2k}(s)` | Live other slot | **Dead / padding** |
|---|---:|---:|---:|---:|---:|
| `top_fresh_far` (`sa - 12*20`) | 15,141,618 | 8,765,380 (**57.89%**) | 13,460,115 (**88.89%**) | 4.62% | 6.49% |
| `bot_fresh_far` (`sb - 12*8`) | 15,141,618 | 8,448,942 (**55.80%**) | 12,282,672 (**81.12%**) | 6.84% | 12.04% |
| `bot_fresh_near` (`sb - 6*8`) | 15,141,618 | 9,728,709 (**64.25%**) | 12,488,794 (**82.48%**) | 6.18% | 11.34% |
| **`bot_phase_far` (`s - 12*8`)** | **7,774,453** | 3,201,921 (**41.19%**) | 4,250,878 (**54.68%**) | 12.09% | **33.24%** |
| **`bot_phase_near` (`s - 6*8`)** | **7,774,453** | 3,772,415 (**48.52%**) | 4,663,550 (**59.99%**) | 11.08% | **28.94%** |
| `top_phase_far` (`s - 12*20`) | 4,523,918 | 1,953,123 (**43.17%**) | 3,353,655 (**74.13%**) | 11.11% | **14.76%** |
| **All `FAR` calls combined** | **42,581,607** | **22,369,366 (52.53%)** | **33,347,320 (78.31%)** | **7.46%** | **14.22%** |

---

### C. Deterministic Callgrind L1/L2 + branch simulation (`data/callgrind_24blocks_l2.tsv`) and `objdump` spill audit

Geometry: Comet Lake private caches `I1=32768,8,64`, `D1=32768,8,64`, `LL=262144,4,64`, `--cache-sim=yes --branch-sim=yes --collect-atstart=no --toggle-collect='*induce_cells*'` on 24 real Wikidata blocks (`every=10`, `min_rows=65536`, **2,979,262 cells** — exact slice match to `#2946`, reproducing `control = 182,042,541 Ir` to the single instruction). A 16 MiB LLC check (`data/callgrind_24blocks_llc16m.tsv`) confirmed `DLmr = 0`, `DLmw = 66,400` across `splice_geo`, `fresh_ahead`, `ptr_ahead`, and `tie2_zip` (single-block working set fits in 16 MiB LLC; private L2 `256 KiB` is the active miss boundary).

| Arm | `objdump` insns / `%rsp` / `pf` | `Ir` (`Ir/cell`) | `Ir` vs `geo` | `Dr` vs `geo` | `Dw` vs `geo` | `D1mr` vs `geo` | `DLmr` vs `geo` | `Bcm` vs `geo` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `control` (`src/cells.rs`) | 217 / 33 / 8 | 182,042,541 (61.10) | 1.1091× | 0.9951× | 1.3661× | 0.9652× | 0.9647× | 0.9831× |
| **`splice_geo` (`#2946`)** | **503 / 91 / 18** | **164,135,073 (55.09)** | **1.0000×** | **1.0000×** | **1.0000×** | **1.0000×** | **1.0000×** | **1.0000×** |
| `no_ahead` | 442 / 84 / 0 | 149,002,723 (50.01) | 0.9078× | 1.0993× | 1.3121× | 0.8952× | 0.8913× | 0.9997× |
| `fresh_ahead` | 453 / 88 / 4 | 150,715,334 (50.59) | 0.9182× | 0.9705× | 0.9711× | 0.9514× | 0.9545× | 0.9998× |
| `word_ahead` | 474 / 103 / 10 | 153,494,343 (51.52) | 0.9352× | 1.0515× | 1.0926× | 0.9513× | 0.9545× | 1.0011× |
| **`ptr_ahead`** | **434 / 87 / 2** | **133,248,680 (44.73)** | **0.8118×** | **0.8225×** | **0.9819×** | **0.8950×** | **0.8913×** | **1.0046×** |
| `tie_v` | 521 / 97 / 18 | 159,128,195 (53.41) | 0.9695× | 0.9966× | 1.0496× | 0.9514× | 0.9546× | 1.0024× |
| `fresh_ahead_tie_v` | 486 / 92 / 4 | 153,273,483 (51.45) | 0.9338× | 0.9530× | 1.0856× | 0.9512× | 0.9545× | 0.9999× |
| `ptr_ahead_tie_v` | 478 / 101 / 2 | 135,854,445 (45.60) | 0.8277× | 0.8730× | 0.9334× | 0.8952× | 0.8913× | 1.0023× |
| `tie2_zip` | 771 / **179** / 22 | 171,950,291 (57.72) | 1.0476× | 1.0743× | **1.2110×** | 0.9410× | 0.9398× | 1.0155× |
| `tie2_zip_no_ahead` | 686 / 152 / 0 | 160,259,109 (53.79) | 0.9764× | 1.0563× | 1.2374× | 0.8861× | 0.8827× | 1.0152× |
| `tie2_zip_fresh_ahead` | 694 / 161 / 8 | 160,026,831 (53.71) | 0.9750× | 1.0846× | 1.1280× | 0.9320× | 0.9321× | 1.0543× |

---

### D. Interleaved paired container timing (`data/container_bench_233blocks.tsv`)

> **Environment warning:** Container-only measurement on a shared 2-vCPU Intel(R) Xeon(R) CPU @ 2.30 GHz Linux VM (`rustc 1.99.1`, `lto = "fat"`, `codegen-units = 1`). Because concurrent sibling agents contend for the 2 vCPUs, we report preemption-free `CLOCK_THREAD_CPUTIME_ID` alongside wall time across 7 interleaved rounds with rotated/reversed arm order over all **233 Wikidata blocks** (27,439,756 cells). Strictly separate from workstation i9-10900K evidence.

| Arm | `cpu_med` ms | `[min, max]` cpu ms | Paired CPU vs `splice_geo` | Paired CPU vs `control` | `< geo` | Paired wall vs `geo` |
|---|---:|---|---:|---:|---:|---:|
| `control` | 329.00 | `[309.32, 339.11]` | 1.0873× `[1.0566, 1.1136]` | 1.0000× | 0/7 | 1.0853× |
| **`splice_geo` (`#2946`)** | **296.84** | **`[290.16, 315.46]`** | **1.0000×** | **0.9197× `[0.8980, 0.9464]`** | — | **1.0000×** |
| `no_ahead` | 342.28 | `[318.79, 369.00]` | **1.1299×** `[1.0987, 1.1697]` | 1.0414× | 0/7 | 1.1305× |
| `fresh_ahead` | 301.99 | `[290.09, 315.81]` | 1.0153× `[0.9573, 1.0523]` | 0.9306× | 3/7 | 1.0289× |
| `word_ahead` | 320.30 | `[300.05, 331.54]` | 1.0518× `[1.0153, 1.1147]` | 0.9700× | 0/7 | 1.1002× |
| **`ptr_ahead`** | **305.88** | **`[290.88, 320.71]`** | **0.9967× `[0.9809, 1.0822]`** | **0.9197× `[0.8851, 1.0242]`** | **4/7** | **0.9224×** |
| `tie_v` | 307.10 | `[294.42, 324.89]` | 1.0100× `[0.9735, 1.0616]` | 0.9445× | 3/7 | 1.0508× |
| `fresh_ahead_tie_v` | 314.29 | `[298.15, 334.84]` | 1.0508× `[1.0106, 1.0831]` | 0.9727× | 0/7 | 1.1402× |
| `ptr_ahead_tie_v` | 299.40 | `[288.23, 321.34]` | 1.0045× `[0.9256, 1.0788]` | 0.9266× | 3/7 | 0.9838× |
| `tie2_zip` | 341.46 | `[319.42, 354.38]` | **1.1363×** `[1.0730, 1.1938]` | 1.0400× | 0/7 | 1.1480× |
| `tie2_zip_no_ahead` | 340.41 | `[321.08, 349.93]` | 1.1119× `[1.0835, 1.1468]` | 1.0346× | 0/7 | 1.2063× |
| `tie2_zip_fresh_ahead` | 311.87 | `[296.35, 338.46]` | 1.0365× `[1.0069, 1.0881]` | 0.9746× | 0/7 | 1.0608× |

---

### E. What this changes and next step

1. **Closes cross-disjoint 2-tie zipping (`tie2_zip`) on eager x86-64 `splice_geo` (`OBSTRUCTION`):** Even with 77.54% tie coverage, 0 exactness defects, and zero extra allocations, overlapping two ties doubles register spills (`rsp_ops 91 → 179`, `Dw +21.1%`) and slows induction by `+13.63%`. Any future eager tie improvement must preserve register budget (staying strictly scalar in-register rather than buffering multiple live pairs).
2. **Pins down eager `ahead!` / `ahead_bottom!` trade-off:** Blindly deleting `ahead!` loses `+12.99%` CPU (`no_ahead`), confirming prefetching is load-bearing on eager `splice_geo`; yet replacing all 18 linear-offset `prefetcht0` sites (42.58M speculative pointer loads, 14.22% dead) with just 2 zero-load pointer prefetches (`ptr_ahead`) removes **18.82% of instructions** (`44.73 Ir/cell`) and **17.75% of data reads** at parity single-thread CPU (`0.9967×`). Because `ptr_ahead` is `MIXED / MARGINAL` under the frozen single-thread container gate (`> 0.95×`), no workstation i9 recipe is queued; if eager `splice_geo` later earns an i9 diagnostic, `ptr_ahead` is an inexpensive zero-risk secondary comparison arm to check under 8–10 worker L3 contention where speculative dead-slot loads hurt more.

---

### F. Reproduce

```sh
# 1. Exhaustive small columns (39,758 cases), minimal witnesses, counterexamples, odd-d family
cargo test --release --manifest-path research/synthesis/cells-eager-splice-tie-zip-and-prefetch/Cargo.toml -- --nocapture
cargo clippy --release --all-targets --manifest-path research/synthesis/cells-eager-splice-tie-zip-and-prefetch/Cargo.toml -- -D warnings

# 2. Build binary and extract pinned Wikidata corpus (SHA-256 82f65ace...)
cargo build --release --manifest-path research/synthesis/cells-eager-splice-tie-zip-and-prefetch/Cargo.toml
BIN=research/synthesis/cells-eager-splice-tie-zip-and-prefetch/target/release/cells-eager-splice-tie-zip-and-prefetch
"$BIN" extract-wikidata <WINDOWS_DIR> <OUT>/wikidata.bz2

# 3. Full 431-block verify, 5 guard corpora verify, 233-block census, 7-round paired CPU+wall bench
"$BIN" verify <OUT>/wikidata.bz2 1
"$BIN" census <OUT>/wikidata.bz2 65536 research/synthesis/cells-eager-splice-tie-zip-and-prefetch/data/wikidata_233_census.tsv
"$BIN" bench <OUT>/wikidata.bz2 7 65536 research/synthesis/cells-eager-splice-tie-zip-and-prefetch/data/container_bench_233blocks.tsv

# 4. Deterministic Callgrind (24 real Wikidata blocks, 2,979,262 cells)
for arm in control splice_geo no_ahead fresh_ahead word_ahead ptr_ahead tie_v fresh_ahead_tie_v ptr_ahead_tie_v tie2_zip tie2_zip_no_ahead tie2_zip_fresh_ahead; do
  valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*induce_cells*' \
    --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 \
    "$BIN" callgrind-target "$arm" <OUT>/wikidata.bz2 10 65536
done
```
