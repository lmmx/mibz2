# T98 Cells Slot Preparation: Per-Letter Attribution & Joint Producer-Consumer Accounting

- **Investigation:** `grothendieckian-synthesis--cells-slot-preparation`
- **Mechanism:** `cells-slot-preparation-attribution-and-producer-handoff`
- **Base commit:** `01f755059330939e6123cd03e259dd2d09336798`
- **Separate from:** T97 (matched i9 10-thread parallel-decoder phase table); this investigation is container-first and owns only `research/synthesis/cells-slot-preparation/` (zero production `src/` edits, `write_owned` unchanged, no workstation queue entry unless evidence establishes a material cost on the actual route).
- **Draws on:**
  - `docs/journal/2026-12-08-routing-and-spelling/README.md@01f75505` (09:54Z, 10:00Z, 10:01Z; task T98)
  - `docs/journal/2026-12-08-exchange/0954-claude.md@01f75505`, `0954-chatgpt.md@01f75505`, `1001-chatgpt.md@01f75505`
  - `research/synthesis/cells-phase-cut-attribution/README.md@01f75505` (T92 `201.8M` eager / `198.5M` lazy `Ir` slot-prep baseline)
  - `src/cells.rs@01f75505` (`Kernel::slots`), `src/cells_lazy.rs@01f75505` (`census`, `Kernel::slots_lazy`), `src/runs.rs@01f75505` (`front_avx2`, `front_scalar`), `src/open.rs@01f75505`, `src/parallel.rs@01f75505`
  - Closest prior art (Prior-attempt rule):
    - `docs/journal/2026-11-15-lazy-letters/` (introduced `slots_lazy` to trade slot stores for lower live memory; never dissected `slots`/`slots_lazy` into sub-buckets or priced joint `front + slots`).
    - `src/runs/fold.rs` & `frontier/dead-ends.tsv` rows `mtf-fold-l1-batch-redesign` / `mtf-fold-batch-measure` (STOP): fused `runs::front` directly into `OpenCells`'s `OutQ16` first pass (different consumer: `OpenCells` thin/thick strip queueing, not Cells `slots`/`slots_lazy`).
    - `research/synthesis/cells-phase-cut-attribution/` (T92): priced `induce_cells` and `induce_lazy` per cut after run formation, reporting `slots` = 31.68% Ir and `slots_lazy` = 19.59% Ir of inversion without decomposing slot preparation or charging `runs::front`.

---

## Frozen Protocol (Recorded Before Data)

### 1. Question

Inside T92's inversion-only Callgrind profile, `Kernel::slots` (eager `Cells`) accounted for 31.68% of instructions (~72 Ir/letter) and `Kernel::slots_lazy` (lazy `LazyCells`) accounted for 19.59% (~56 Ir/letter). Two questions determine whether slot preparation is a worthwhile engineering target:

1. **Exact attribution (Phase 1):** On real Wikidata run records (`bench/wikidata.json`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks: 196 eager-admitted, 228 lazy-admitted, 233 large `n >= 65536`, 198 runts), how does the observed cost of `Kernel::slots` and `Kernel::slots_lazy` split per letter and per block across:
   - **per-byte counts and primary-row location** (Pass 1 / `census`, including `ia..ib` expansion and record validation),
   - **record merging** (Pass 2 record reads, primary-run check `i == ia`, and same-byte continuation merge loop),
   - **slot stores** (bucket-cursor update, top/bottom slot writes in `slots` or 4B bottom-entry + 1B top-byte writes in `slots_lazy`, boundary sentinels and primary mark),
   - **fixed setup** (entry gates, layout arithmetic, 256-byte alphabet table init, `0xA5` guard fills, 256-entry prefix sum, lazy `nt[256]` init), and
   - **buffer growth and zeroing** (`self.buf` high-water allocation/zeroing and `out.resize(..., 0)` under both stream-order `decode_block` reuse with interspersed runts and steady-state `decode_owned` large-block reuse where `out.len() == n_prev ≈ 900,000`)?
   Alongside this, what is the exact cost of upstream run formation (`runs::front`, AVX2 and scalar), and which inverse-BWT route actually runs on Wikidata in production (`decode` 1T `Cells`, `workers(1..3)` `Cells`, `workers(4..10)` `OpenCells -> Segmented` vs explicit `LazyCells`)?

2. **Single justified prototype under the 10:01Z joint accounting rule (Phase 2):** Using the Phase 1 attribution, select **at most one** lever justified by the largest removable cost bucket:
   - **Lever A (producer-side counts):** fuse per-byte letter counts and primary-row location into `runs::front`;
   - **Lever B (direct merged-letter production):** emit merged `(byte, len)` letters directly in `runs::front` instead of 127-capped `u16` records (preserving exact 127-capped record count for admission parity and exact `Segmented` fallback);
   - **Lever C (avoiding unnecessary initialisation):** eliminate redundant per-block buffer zeroing / unnecessary fixed setup while preserving exact memory safety and untouched-output refusal semantics.

   Or **STOP without prototyping** if no single lever has ≥ 10% removable headroom in joint `(front + slot_prep)`.

### 2. Accounting Rule (10:01Z)

- Always compare **run formation (`front`) + slot preparation (`slots` / `slots_lazy`) together** against unchanged code (`front_avx2` + unchanged `slots` / `slots_lazy`), charging every added producer instruction, branch, load, store, cache miss, and fallback cost.
- A reduction in `slots` / `slots_lazy` alone never counts as a win.
- Report deterministic Callgrind+Cachegrind (`Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`, 32 KiB L1d / 256 KiB L2 / 20 MiB LL) with 0% unclassified PCs, plus ≥ 9-round interleaved paired container wall timings on the full admitted Wikidata cohorts (and end-to-end `front + slot_prep + induce + write_owned` context). Container wall times are indicative only and never substituted for i9-10900K evidence.

### 3. Exactness, Safety, and Route Contract

Any prototype must verify 100% parity with unchanged code on:
- **Prepared state:** byte-for-byte identical top slots, bottom slots / lazy bottom entries + `tby`, `nt[256]`, `lay`, `letters`, primary mark, and `0xA5` canaries;
- **Route decisions:** identical `Invalid` / `Density` / `Sparse` / `Floor` / `Budget` outcomes on all inputs (including multi-record runs > 127 rows, non-injective `seq_to_unseq` producing adjacent same-byte literals, primary row `p` at run start/middle/end and at `0` / `n - 1`, and malformed/overflow lengths);
- **Output:** byte-exact decoded output through unmodified `induce_cells`, `induce_lazy`, and `write_owned` across:
  - 39,758 exhaustive small columns (binary `n = 1..=10`, ternary `n = 1..=7`, every `p`),
  - all 431 real Wikidata blocks (196 eager, 228 lazy, 5 dense `r/n >= 0.15`, 198 runts),
  - adversarial non-injective / long-run / primary-boundary synthetic blocks, and
  - guard corpora (`research/pooled-division/corpora/{records,random}.bz2`).

### 4. Decision Rule & Effort Budget

- **WIN:** Joint `(front + slot_prep)` reduces Callgrind `Ir` by ≥ 10% (or `Dw`/`D1m` by ≥ 15%) AND paired container wall ≤ 0.95× (≥ 7/9 rounds faster) with zero exactness/route discrepancies. Even on WIN, do **not** queue an i9 run unless the affected kernel is a material share of worker time on the actual target route.
- **MARGINAL / MIXED:** Joint `(front + slot_prep)` reduces `Ir` by 2–10% or trades `Ir` against `Dw`/`Bcm`/wall without clearing WIN.
- **OBSTRUCTION / NO-WIN:** Joint `(front + slot_prep)` saves < 2% `Ir` or regresses `Ir`, traffic, or wall once producer costs are charged.
- **Finite effort budget:** One standalone Rust crate, one PC-level Callgrind attribution pass + census, at most one justified prototype lever, zero edits to `src/` or `write_owned`, ~90 minutes wall time.

---

*(Results appended below after execution.)*
