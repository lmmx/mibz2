# Registration: Dense-corpora composition-tree context selection census

Frozen on 6 December 2026 on base `origin/master` `48da8f28060f818f4dbb8ae2b8b991350bd623ac`,
before any probe implementation, corpus build, or data read.

- **Investigation:** `permutation-product-discovery--dense-composition-tree-census`
- **Mechanism:** `composition-tree-context-selection-census`
- **Draws on:**
  - `docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md` (Lead 6)
  - `docs/journal/2026-12-05-algebra-of-computational-structures/derivation-composition-and-branching.md`
  - `frontier/atlas/products/2026-12-06-derived-column-routing.md`
  - `frontier/atlas/products/2026-12-01-kgram-flat-frontier.md` (#2109)
- **Kind:** Exact structural census and falsifier only. **No timing, no consumer benchmark, no `src/` or `frontier/atlas/catalog.json` edits, no workstation queue entry.**

## Question

On dense non-Open corpora — prose (`docs_md`), code (`src_rs`), and JSON (`repo_json`), where
single max-frequency `top_kgram` (`k = 1..4`) return maps failed `0 / 12` cells in `#2109`
(`U_1 / n = 26.3–98.3%`, `total_B / n = 0.936–2.116`) — does choosing contexts through the
derived-BWT **composition tree** (longer, rarer branching contexts, both single contexts across
all depths `|w| >= 1` and prefix-free multi-context antichains `A = U_{i=1}^m I(w_i)` at branch
points) combined with derived-column routing (`derived_select_rle_u8`) move the run-density
(`r / n`) failure boundary past `r / n = 0.21`?

## Exact contract and byte model

For any block BWT column `L[0..n)` (stable-`LF` forward permutation `FL`, primary index `orig_ptr`)
and any anchor set `A` that is a prefix-free union of `m >= 1` disjoint branching context intervals
`I(w_1), ..., I(w_m)` in BWT order (single context: `m = 1`):

- **Exact first-return semantics:** `k = |A|`. Each anchor `r in A` emits its exact forward
  `FL`-return word `R(r)` up to the next hit in `A` (handling multi-cycle and non-primitive blocks
  explicitly; reporting cycle/primitivity classes). Distinct return words form dictionary `V` of
  cardinality `sigma_D = |V|` with total distinct-word byte length `spelling_B = sum_{v in V} |v|`.
  One-use transcript bytes `U_1 = sum_{v in V: count(v) == 1} |v|`.
- **Derived column runs `r_D`:** Ordering `A` by original BWT row index, let `L_A[j]` be the word
  code of the excursion entering anchor `j` (equivalently, `F`-band count of `FL_A` where adjacent
  rows `r, r+1` in `A` share a band iff they have the same return word and `dest(r+1) == dest(r) + 1`
  inside `A`). For `m = 1`, `L_A = L_D(w)` is the exact derived BWT column and `r_A = r_D(w)`.
  (Note: the single primary-row exception `orig_ptr not in A` adds at most `+1` split / `48 B`
  metadata; we check both `A` alone for exact `derived-column-routing` parity and `A U {orig_ptr}`
  for exact `kgram-flat-frontier` parity.)
- **Representation byte models (charged in full per block):**
  1. `FlatCsr32` (control matching `#2109`):
     - `edges_B = 4 * k` if `bits(k) + bits(sigma_D) <= 32` else `8 * k`, where `bits(x) = ceil(log2(max(2, x)))`;
     - `dict_B = spelling_B + 4 * (sigma_D + 1) + 32`;
     - `total_B_flat = edges_B + dict_B + 8 * m`.
  2. `derived_select_rle_u8 + CSR32` (primary derived-column routing model, matching `2026-12-06-derived-column-routing.md`):
     - `band_entry_B = 4` if `k <= 65535 && sigma_D <= 65535` else `8`;
     - `routing_B_u8 = k + 4 * max(1, ceil(k / 256)) + band_entry_B * r_D + 48 + 8 * m`;
     - `dict_B = spelling_B + 4 * (sigma_D + 1) + 32`;
     - `total_B_rle_u8 = routing_B_u8 + dict_B`.
  3. `derived_select_rle + CSR32` (1-bit rank reference floor, reported alongside):
     - `routing_B_1b = 8 * max(1, ceil(k / 64)) + 4 * max(1, ceil(k / 256)) + band_entry_B * r_D + 48 + 8 * m`;
     - `total_B_rle_1b = routing_B_1b + dict_B`.
  4. Representation-independent floors (reported separately): `U_1 / n` and `spelling_B / n`.

## Pinned corpora (SHA-256 verified before running)

All four corpora match `kgram-flat-frontier` (#2109) and `derived-column-routing` byte-for-byte:

1. `docs_md-base.bz2` (built from `2fed5f184bf66ddaa50c72779a126dafe7811eef` via `bench/text_knee.py`):
   SHA-256 `ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a` (`13` blocks `>= 1024 B`, `11,469,536` B, prose).
2. `src_rs-base.bz2` (built from `2fed5f18`):
   SHA-256 `dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b` (`10` blocks `>= 1024 B`, `8,174,142` B, Rust source).
3. `repo_json-base.bz2` (built from `2fed5f18`):
   SHA-256 `d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657` (`11` blocks `>= 1024 B`, `9,459,265` B, JSON).
4. `wikidata.bz2` (rebuilt from `origin/bench-data` `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a` via `bench/wikidata.py`):
   SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; the frozen `116` held-out Open-admitted blocks (`104,398,845` B) as Open-regime control.

## Exactness gates (E0, E1 — mandatory before metrics)

- **E0 (Synthetic oracle parity):** Verify the fast SA/LCP composition-tree derived-column census
  engine against a direct brute-force `FL` walk oracle on a deterministic suite of synthetic texts
  (binary/ternary/quaternary random primitive strings `n = 8..200`, periodic strings `u^q`, and
  multi-cycle BWT columns `L`):
  - Every branching context `w` in the suffix tree (`|I(w)| >= 2`);
  - Random prefix-free antichains `S = {w_1, ..., w_m}` (`m = 1..8`).
  Require `0` mismatches on `(k, sigma_D, r_D, spelling_B, U_1)`.
- **E1 (Real-corpus parity with prior receipts):**
  - On the `116` held-out Wikidata blocks for `top_3gram` (`I(w)` alone), reproduce exact totals
    `sum k = 2,831,933`, `sum sigma_D = 422,571`, `sum r_D = 741,399` from
    `2026-12-06-derived-column-routing.md`.
  - On `docs_md`, `src_rs`, `repo_json` for `top_{1,2,3,4}gram` (`I(w) U {orig_ptr}`), reproduce
    exact `visits` and `U_1` bytes from `2026-12-01-kgram-flat-frontier.md` (`0` mismatches).

## Measurements (Q1, Q2, Q3)

1. **Q1 — Exhaustive single-context composition tree census (all branching depths `|w| >= 1`):**
   - For every block across all 4 corpora, enumerate the suffix tree of branching (right-special)
     contexts `w`.
   - Evaluate **every** branching context with `|I(w)| >= 64` exhaustively, plus the top `100`
     deepest/longest maximal-repeat contexts with `|I(w)| in [2, 63]` per block (to rule out any
     rare-long-context surprise).
   - Record per block and corpus-aggregated:
     - Baselines `top_1gram .. top_4gram` (both `FlatCsr32` and `derived_select_rle_u8 + CSR32`);
     - Oracle best single branching context by `total_B_rle_u8 / n`, by `total_B_flat / n`, and by
       `U_1 / n`, plus oracle best joint-gate-passing context (if any);
     - Composition-tree depth-bucket (`|w| = 1, 2, 3, 4, 5..8, 9..16, >16`) and frequency-bucket
       (`k/n`) profiles of best `U_1/n`, best `total_B_rle_u8/n`, median `r_D/k`, and `r_D/k` vs
       original `r/n`;
     - Composition-chain descent from `top_1gram` along highest-reuse / lowest-`total_B` children.
2. **Q2 — Prefix-free multi-context composition-tree cuts (`m` disjoint branching contexts):**
   - On all 34 dense blocks (and 20 representative Wikidata blocks for control, or all 116 if within
     runtime budget), test prefix-free antichains `S = {w_1, ..., w_m}` (`m in {2, 4, 8, 16, 32, 64}`)
     constructed from the composition tree:
     - **M1a (top-m length-gated branching contexts, `|w| >= 2`):** greedy disjoint selection by
       `|I(w)|` (excluding self-overlapping pure-whitespace contexts in M1b variant);
     - **M1c (branch-point score `|I(w)| * |w|` for `|w| >= 2`):** longer, rarer branch points;
     - **M2a (greedy total-byte oracle, `|w| >= 2`):** starting from empty set, greedily add up to
       `m = 64` disjoint branching contexts (from top-256 candidate pool by `|I(w)|` with `|w| >= 2`)
       minimizing exact `total_B_rle_u8`;
     - **M2b (unrestricted greedy oracle, `|w| >= 1`):** same greedy byte minimizer over top-256
       branching contexts including 1-grams (`|w| >= 1`), and separately minimizing `U_1 / n`.
   - Record exact `k/n`, `r_D/k`, `sigma_D/k`, `U_1/n`, `spelling_B/n`, `routing_B_u8/n`,
     `total_B_rle_u8/n`, and `total_B_rle_1b/n` for every `m`.
3. **Q3 — Run-density (`r / n`) boundary map across all 150 blocks:**
   - Tabulate exact per-block `(r/n, best single U_1/n, best single total_B_rle_u8/n, best multi U_1/n,
     best multi total_B_rle_u8/n, best r_D/k)` across all 34 dense blocks + 116 Open Wikidata blocks.
   - Separate routing-byte failure from spelling/transcript (`U_1/n`, `spelling_B/n`) failure.

## Frozen decision rule

Compactness gate (identical to `#2109`, now using `derived_select_rle_u8 + CSR32` total bytes):
- **Non-transcript:** `U_1 / n <= 25.0%`
- **Compact footprint:** `total_B_rle_u8 / n <= 0.60`

Verdicts:
- **MOVES_BOUNDARY (PASS — single context):** At least 1 of the 3 dense corpora (`docs_md`,
  `src_rs`, `repo_json`) clears BOTH `U_1 / n <= 25.0%` and `total_B_rle_u8 / n <= 0.60` in
  corpus aggregate under a single branching context `w` chosen per block from the composition tree.
- **MOVES_BOUNDARY_MULTI (CONDITIONAL PASS — multi-context antichain):** `0 / 3` dense corpora
  pass with a single context, **but** at least 1 of the 3 dense corpora clears BOTH gates in
  corpus aggregate under a prefix-free multi-context composition-tree cut (`m <= 64`, all routing
  and `8*m` interval metadata charged).
- **BOUNDARY_UNCHANGED (SCOPED OBSTRUCTION):** `0 / 3` dense corpora pass under both Q1 (exhaustive
  single-context composition tree) and Q2 (prefix-free multi-context cuts `m <= 64`). Report the
  exact per-corpus and per-block floors (`U_1/n`, `spelling_B/n`, `total_B_rle_u8/n`), diagnose
  transcript vs routing dominance, and do not proceed to consumer timing.

## Budget and outputs

- Finite effort budget: 4 active work hours within this session, local CPU only, no workstation
  queue, no timing runs.
- Code location: standalone `#![forbid(unsafe_code)]` Rust crate under
  `research/permutation-product-probes/dense-composition-tree-census/`, using only public `mibz2`
  APIs; `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, and
  `cargo test --release` clean.
- Outputs: `INVESTIGATION.md`, `findings.tsv`, raw per-block/summary TSVs and logs under `data/`
  with `data/SHA256SUMS` and `data/env.txt`, immutable receipt
  `frontier/atlas/products/2026-12-06-dense-composition-tree-census.md`, and one concise delta.
