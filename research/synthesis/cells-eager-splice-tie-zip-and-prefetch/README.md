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
