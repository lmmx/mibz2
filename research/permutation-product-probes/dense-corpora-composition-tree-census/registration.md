# Registration: Dense-corpora composition-tree context selection census

Frozen on 6 December 2026 on `origin/master` `ee1c8875379c7429a69cdbd2eb4474914e88ea0d` before any probe implementation, corpus build, or measurement.
Investigation: `permutation-product-discovery--dense-corpora-composition-tree-census` (programme `permutation-product-discovery`, mechanism `composition-tree-branch-context-census`).

## Primary sources and research question

Two established findings frame this investigation:

1. **Cross-corpus transcript-wall obstruction for single-interval `top_kgram` (`k = 1..4`)** ([`2026-12-01-kgram-flat-frontier.md`](../../../frontier/atlas/products/2026-12-01-kgram-flat-frontier.md), Q2): on the dense non-Open text panel (`docs_md` prose, `src_rs` Rust code, `repo_json` JSON; `0 / 34` blocks Open-admitted, `r/n >= 0.21`), every `top_kgram` (`k in {1, 2, 3, 4}`) fails both non-transcript compactness gates (`U_1/n <= 25.0%` and `total_B / n <= 0.60`), with `k = 1` exploding in visits/footprint (`total_B / n = 1.386..2.116`, `U_1/n = 26.3..30.3%`) and `k >= 2` collapsing into `76.6..98.2%` one-use transcripts (and on `src_rs`/`repo_json`, `top_2gram`/`top_3gram` pick self-overlapping whitespace indentation with `42.6..66.6%` 1-byte visits).
2. **Derived-column routing and the composition tree** ([`2026-12-06-derived-column-routing.md`](../../../frontier/atlas/products/2026-12-06-derived-column-routing.md), [`derivation-composition-and-branching.md`](../../../docs/journal/2026-12-05-algebra-of-computational-structures/derivation-composition-and-branching.md)): on held-out Wikidata `top_3gram` (`r/n < 0.21`), derived-BWT run clustering (`r_D / k = 26.18%`, mean run length `3.820`) cuts routing bytes to `0.516x` `packed_edges` via `derived_select_rle_u8`. The family of distinct forward context intervals `I(w)` of a BWT block forms a tree (the cyclic suffix / LCP-interval tree) whose internal nodes are the **right-special (branching) contexts** `w` of arbitrary depth `d = |w| >= 1`, where unary right extensions collapse to the same interval.

**Question (census only, before any timing):**
On dense non-Open corpora (`docs_md`, `src_rs`, `repo_json`) and across the `r/n` run-density continuum (all `431` blocks of `wikidata.bz2` plus the `34` dense-panel blocks = `465` blocks), does choosing derived-BWT contexts through the **composition tree** — longer, rarer contexts at right-special branch points (both **single branch-point contexts** of arbitrary depth `d >= 1` and **multi-context prefix-free branch-point antichains**) — move the run-density / compactness / derived-routing boundary relative to single-interval `top_kgram` (`k = 1..4`)?

## Contract, scope, and non-claims

- **Census only, before any timing:** Zero wall-time benchmarking, zero workstation runs, zero `src/`, root `Cargo.*`, `bench/`, or `frontier/atlas/catalog.json` edits. All deliverables live inside `research/permutation-product-probes/dense-corpora-composition-tree-census/`, one receipt under `frontier/atlas/products/`, and one delta under `frontier/deltas/`.
- **Standalone safe crate:** `#![forbid(unsafe_code)]`, public `mibz2` API only, `cargo fmt --check` and `cargo clippy --release -- -D warnings` clean.
- **Exactness contract:**
  1. Synthetic suite (`>= 15` fixtures covering `n = 1..2`, primitive, periodic `(abac)^4`/`(abac)^64`, self-overlapping contexts, `run_heavy`, `json_rep`, `dense_lcg`, multi-cycle, `orig_ptr` inside/outside): verify `100%` identity between:
     - exact `FL`-walk + `HashMap<&[u8]>` return-map extraction (and byte-exact reconstruction vs `mibz2::bwt::walk`), and
     - `O(k log k)` `SA + Kasai LCP` single-context derived-model census (`k`, `|V|`, `U_1`, `spelling_B`, `r_D`, `fl_d`),
     plus exactness of multi-context prefix-free antichain return-map reconstruction vs `mibz2::bwt::walk` (`0` mismatches).
  2. Real-corpus continuity check: on the frozen `116` held-out primary Wikidata blocks (`82f65ace...`), verify exact agreement on `top_3gram` with `kgram-flat-frontier` / `derived-column-routing` (`k = 2,831,933`, `r_D = 741,399`, `derived_select_rle_u8` routing `5,847,585 B`, `U_1/n = 16.97%`), and on `docs_md`, `src_rs`, `repo_json` verify exact agreement on `top_1gram..top_4gram` with `kgram-flat-frontier` Part 2.
  3. On every real block, assert single-cycle primitivity (`num_cycles == 1`) before using cyclic `SA + LCP` (falling back to exact `FL`-walk if any non-primitive/multi-cycle block occurs, and logging any such block).
- **Exact full byte accounting (no hidden bytes, matching `kgram-flat-frontier` and `derived-column-routing`):**
  For any anchor set `A` of size `k` (with `orig_ptr` handled exactly via `PrimaryRule` for derived routing and explicit inclusion for `FlatSpan`/`FlatCsr32`):
  - `k`: number of anchors (`|A|`; `k_I = |I(w)|` for pure derived column `L_D`);
  - `|V|`: distinct deduplicated return words (`σ_D`);
  - `spelling_B`: sum of lengths of distinct return words `+ 32 B` trailing chunk pad per block;
  - `U_1`: sum of lengths of 1-use return words (frequency `1` in the block), and `U_1 / n`;
  - `packed_edges_B`: `4 * k` bytes (`u32` edge per anchor);
  - `flat_dict_B`: `8 * |V| + spelling_B`; `csr32_dict_B`: `4 * (|V| + 1) + spelling_B`;
  - `flat_c32_total_B = packed_edges_B + flat_dict_B`; `csr32_c32_total_B = packed_edges_B + csr32_dict_B`;
  - `r_D`: exact number of slope-`+1` equal-word `F`-bands of `FL_D` (`same_band = word_id[r] == word_id[r-1] && fl_d[r] == fl_d[r-1] + 1`; equals `L_D` run count for every single-context derived BWT `D_w(T)`);
  - `derived_rle_u8_routing_B`: exact `DerivedSelectRleU8` routing bytes (`code_bytes + support_bytes + exception_meta_bytes`, where `code_bytes = k + 2 * r_D`, `support_bytes = 4 * ceil(k / 256) + 2 * r_D`, `exception_meta_bytes = 48` when `k <= 65535 && |V| <= 65535`; when `k > 65535` or `|V| > 65535`, wide 32-bit variant `u32` code + `u32` delta charges `code_bytes = k + 4 * r_D`, `support_bytes = 4 * ceil(k / 256) + 4 * r_D`, `exception_meta_bytes = 48`, flagged explicitly in `wide_blks`!);
  - `derived_rle_u8_csr32_total_B = derived_rle_u8_routing_B + csr32_dict_B`;
  - `derived_rle_u8_flat_total_B = derived_rle_u8_routing_B + flat_dict_B`;
  - `H_0(L_D)`: empirical zero-order entropy of return-word frequencies (`bits / anchor`).

## Corpora (all SHA-256 verified before running)

1. **Dense non-Open text panel** (rebuilt from pinned commit `2fed5f184bf66ddaa50c72779a126dafe7811eef` via `bench/text_knee.py`):
   - `docs_md` (`13` blocks `>= 1024 B`, `11,469,536 B`, `base_bz2_sha256 = ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a`);
   - `src_rs` (`10` blocks `>= 1024 B`, `8,174,142 B`, `base_bz2_sha256 = dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b`);
   - `repo_json` (`11` blocks `>= 1024 B`, `9,459,265 B`, `base_bz2_sha256 = d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657`).
2. **Run-density continuum reference (`wikidata.bz2`)** (rebuilt from `origin/bench-data` via `bench/wikidata.py`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`):
   - All `431` blocks stratified by `r/n` (including the `116` held-out primary blocks, the remaining `117` train primary blocks, and any non-Open `r/n >= 0.21` or `r/n < 1/64` blocks).

## Frozen census arms

### Part A — Controls (every block across all 4 corpora)
- `ctrl_open_l_le_16`: Open's `l_le_16` anchor mask (`L`-runs of length `<= 16`).
- `top_1gram`, `top_2gram`, `top_3gram`, `top_4gram`: single most frequent `k`-gram interval (exact `kgram-flat-frontier` baseline).

### Part B — Exhaustive single-context composition-tree oracle & deterministic tree selectors
On every block, build the exact cyclic composition tree (all right-special branch points `[lo, hi)` of depth `d = lcp >= 1`) and evaluate **every branch-point node with `k >= 64`** (`k >= 256` fallback documented only if any pathological block exceeds budget; target is full `k >= 64` on all 34 dense blocks and all 431 Wikidata blocks):
1. **In-tree exhaustive oracles (upper-bound screen per block, over all branch points `k >= 64` of any depth `d >= 1`):**
   - `oracle_single_min_derived_total`: branch point minimizing `derived_rle_u8_csr32_total_B / n`;
   - `oracle_single_min_derived_total_nontranscript`: branch point minimizing `derived_rle_u8_csr32_total_B / n` subject to `U_1 / n <= 25.0%` (or `NONE` if no branch point in the entire tree satisfies `U_1 / n <= 25.0%`);
   - `oracle_single_min_csr32_total`: branch point minimizing `csr32_c32_total_B / n`;
   - `oracle_single_min_u1`: branch point minimizing `U_1 / n` (both unconstrained for `k >= 64` and constrained to `k / n <= 0.15`);
   - `oracle_single_min_rd_over_k`: branch point minimizing `r_D / k` (and `derived_rle_u8_routing_B / packed_edges`);
   - **Depth & density Pareto tables:** best achievable `(U_1/n, derived_total_B/n, csr32_total_B/n, r_D/k, routing_ratio)` stratified by depth bucket `d in {1, 2, 3, 4, 5..8, 9..16, >=17}` and by density bucket `k/n in {>=10%, 5..10%, 2..5%, 1..2%, 0.5..1%, <0.5%}`, plus **non-self-overlapping branch points** (`border(w) == 0`, filtering whitespace/periodic self-overlaps).
2. **Deterministic (zero-parameter) single-context branch-point selectors:**
   - `tree_max_kw`: branch point maximizing `k * d` (total context-covered bytes);
   - `tree_max_kw_nonoverlap`: non-self-overlapping branch point maximizing `k * d`;
   - `tree_deepest_ge_pct(tau)` for `tau in {0.05, 0.03, 0.02, 0.01}`: deepest branch point in the tree with `k >= tau * n` (ties broken by larger `k`);
   - `tree_nonoverlap_deepest_ge_pct(tau)` for `tau in {0.05, 0.03, 0.02, 0.01}`: deepest non-self-overlapping branch point with `k >= tau * n`.

### Part C — Multi-context composition-tree antichains (prefix-free sets of branch points)
On all `34` dense-panel blocks (plus a stratified sample across `r/n` bins of `wikidata`, including all `116` held-out primary blocks and all `r/n >= 0.21` Wikidata blocks):
- `antichain_d1_budget(b)` (`d = 1` ablation): top-`M` single-byte contexts summing to target anchor density `b in {0.03, 0.06, 0.10, 0.15}`;
- `antichain_branch_kw(d_min, b)`: greedy disjoint branch points at depth `d >= d_min` (`d_min in {2, 3, 4, 6}`), ordered descending by `k * d` (`k >= 64`), added while disjoint until total anchor density reaches `b in {0.03, 0.06, 0.10, 0.15}`;
- `antichain_branch_nonoverlap_kw(d_min, b)`: same restricted to non-self-overlapping branch points (`border(w) == 0`);
- `antichain_branch_freq(d_min, b)`: greedy disjoint branch points at depth `d >= d_min` (`d_min in {2, 3, 4}`), ordered descending by `k` (`k >= 64`), until density `b in {0.03, 0.06, 0.10, 0.15}`;
- `antichain_greedy_oracle(b)` (per-block greedy upper-bound check on the dense panel): from the top-64 candidate branch points (`d >= 2, k >= 64`, ranked by `k * d`), greedily add the disjoint branch point that most reduces `derived_rle_u8_csr32_total_B` up to density `b <= 0.15` (stopping if no addition reduces `total_B`).

## Frozen decision rules (C2: never relaxed after data)

Evaluated independently per dense corpus (`docs_md`, `src_rs`, `repo_json`) and across the `r/n` continuum:

1. **Compactness & routing gates (identical to `kgram-flat-frontier` Q2 and `derived-column-routing`):**
   - Non-transcript gate: `U_1 / n <= 25.0%`;
   - Compact footprint gate: `total_B / n <= 0.60` (evaluated separately for `csr32_c32_total_B / n` and `derived_rle_u8_csr32_total_B / n`);
   - Derived-column routing gate: `derived_rle_u8_routing_B / packed_edges_B <= 0.75`.
2. **Per-corpus verdicts:**
   - **BOUNDARY MOVED (PASS):** At least one deterministic composition-tree policy (single branch point or prefix-free branch-point antichain) achieves `100%` exactness, non-trivial contraction (`K / n <= 0.20`), and clears **all three gates** (`U_1 / n <= 25.0%`, `derived_rle_u8_csr32_total_B / n <= 0.60`, `derived_rle_u8_routing_B / packed_edges_B <= 0.75`) on corpus `C` (or shifts the empirical `r/n` passing boundary upward by `>= +0.05` above `top_kgram` `k = 1..4` across the 465-block continuum).
   - **PARTIAL / AXIS-SEPARATED OPENING:** No deterministic policy clears all three gates together, OR only the oracle clears them, OR one axis clears (e.g., derived routing `<= 0.75x`) while `U_1 / n` or `total_B / n` remains above threshold: record the exact separating mechanism and residual gap.
   - **SCOPED COMPOSITION-TREE BOUNDARY INVARIANCE OBSTRUCTION (STOP):** Even the exhaustive single-context composition-tree oracle (all branch points `k >= 64`, any depth `d >= 1`) AND every tested multi-context branch-point antichain fail the non-transcript compactness gates (`U_1 / n <= 25.0%` AND `total_B / n <= 0.60`) on corpus `C`: record the exact oracle floors, the `r/n` transition law, and the quantitative mechanism explaining why branch-point selection does not move the dense-corpus boundary.
