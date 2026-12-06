# Pre-Data Frozen Registration: Monochromatic Composed Jumps for Derived-Column Acquisition

- **Investigation:** `permutation-constructor-golf--monochromatic-composed-jumps`
- **Mechanism:** `monochromatic-band-composed-jump-constructor`
- **Session:** `2dba44ba9022`
- **Base commit:** `origin/master` `f51d6b71`
- **Draws on (provenance):**
  - `frontier/atlas/products/2026-12-06-bwt-direct-return-boundaries.md` (`#2561`)
  - `frontier/atlas/products/2026-12-06-irreducible-chain-derived-runs.md` (`#2525`)
  - `frontier/atlas/constructors/2026-12-06-derived-column-rle-constructor.md` (`#2523`)
  - `research/permutation-constructor-probes/derived-column-wavefront-constructor/` (`#2578`, `w5`)
- **Campaign lead:** Lead 3 of `docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md`.

## 1. Question and Exact Contract

On the 116 held-out Open-admitted Wikidata blocks (`N = 104,398,845` B, `r = 7,508,693` L-runs,
`r_w2 = 2,204,908` width-`>= 2` F-bands), boundary-seeded derived-column construction (`#2561` + `#2578` `w5`)
eliminates `86.33%` (`5.84M / 6.77M`) of non-hitting seeds at step 0 via width-1 F-band extinction,
leaving `1.62M` surviving seeds (`694,817` hitting, `924,999` non-hitting). However, `w5` still pays:

1. **`13,561,102` single-step `Λ⁻¹` (`FL`) pair moves** (`0.130 n`, vs `OpenCells` `13.53M` retained visits),
   even though those moves touch only `1.77M` distinct `(step, F-band)` wavefronts (`7.67×` coalescing); and
2. **`23,573,168` residual `LF` word-spelling steps** (`34.52M` unshared, `10.95M` reused by two-ended chase
   fusion) to spell the `741,512` derived bands (`r_D = 741,399` merged runs, `422,682` distinct words,
   `22,113,560` B dictionary spelling), totalling `37.13M` steps (`2.3–3.2×` four-lane Open on the VM).

**Bounded question:** Can **monochromatic composed jumps** along `F`-bands and `L`-runs (whole-band unary
`FL` contraction, span-deferred wavefront group jumping, bounded-split `K`-piece `FL` contraction, and dual
`LF`-unary / `FL`-unary shared-suffix word spelling) remove the `13.56M` pair-update floor for the `1.62M`
surviving seeds while sharing word suffixes to construct the exact derived column (`derived_select_rle_u8` +
`FlatSpanMap` on `A = I(top_3gram) ∪ {orig_ptr}`, byte-identical to `mibz2::bwt::walk` and exact-band-identical
to `v4e`/`w5`) below `OpenCells` (`13.53M` visits / wall) and `v4d` (`12.00M` elimination steps)? If not,
establish the exact combinatorial and empirical floor bounding boundary-seeded monochromatic-jump constructors
above `OpenCells`.

## 2. Corpus, Admission, and Exactness Contract

- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data` via `bench/wikidata.py`, pinned SHA-256
  `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
- **Admission & split:** Byte-identical to `derived-column-wavefront-constructor` (`233` Open-admitted primary
  blocks; train = first `117`, held-out = last `116`, `104,398,845` B).
- **Exactness:** Every jump operator and constructor arm must reproduce:
  - `0` failures across exhaustive extended BWTs in `{a,b}^{<= 12}` and `{a,b,c}^{<= 8}` (all `18,030` strings,
    including non-primitive and multi-cycle, all occurring contexts `1 <= |w| <= 3`) plus explicit `orig_ptr` /
    periodic / multi-cycle fixtures;
  - `0` mismatches on all `116` held-out Wikidata blocks: exact boundary set (`741,283` `L_D` boundaries +
    `orig_ptr` cuts -> `741,512` bands -> `741,399` merged runs), exact distinct word count (`422,682`), exact
    dictionary spelling bytes (`22,113,560` B), and byte-identical decoded output vs `mibz2::bwt::walk`.

## 3. Staged Protocol, Arms, and Frozen Decision Rules

### Stage 1: Exact Structural Theorems & Exhaustive Small Oracle (`check_jumps.py`)

Prove and exhaustively verify:

1. **Theorem 1 (Whole-Band `FL`-Unary Jump Contraction):** On the `r_w2` width-`>= 2` `F`-bands
   `B_m = [a_m, a_m + ℓ_m) ↦ R_m = [u_m, u_m + ℓ_m)`, define `B_m ->_FL B_{m'}` iff `R_m ∩ A = ∅` and
   `R_m ⊆ B_{m'}` (a single width-`>= 2` `F`-band). Then `ℓ_m <= ℓ_{m'}`, any cycle is an `A`-disjoint
   equal-width periodic component, path compression takes `O(r_w2)` with `0` splits, and every contracted jump
   preserves exact first-hit gaps, hit depths, touch stops, and forward word factors.
2. **Theorem 2 (Span-Deferred Wavefront Group Jumping):** Representing a sorted group of seeds inside `B_m` as
   `(base, offsets [δ_1..δ_s], shared_word_node)` advances all `s` seeds in `O(1)` (`base += Δ_m`, `0` per-seed
   writes) whenever `[base + Δ_m, base + Δ_m + δ_s + 1)` lies inside a single `B_{m'}` disjoint from `A`, and
   reproduces exact hits, depths, and words.
3. **Theorem 3 (Dual `LF`-Unary Contraction & Seed/Non-Unary Duality):** Define `R_j ->_LF R_{j'}` iff
   `B_j ∩ A = ∅` and `B_j ⊆ R_{j'}`. Every width-1 `L`-run outside `A` is trivially `LF`-unary, and a
   width-`>= 2` `L`-run `R_j` is `LF`-non-unary iff `B_j` intersects `A` or contains at least one `L`-run
   boundary (i.e., a step-0 surviving seed or step-0 hit). Thus at most `|S_1| + |hit_step0| + |A-straddlers|`
   runs are `LF`-non-unary, and contracting `LF`-unary chains creates `0` splits while sharing exact reverse word
   factors across runs.
4. **Theorem 4 (Bijective Orbit Disjointness of `LF` Spelling):** Because `LF` is a bijection on `[0, n)`, any
   choice of one representative anchor per derived run has `r_D` pairwise vertex-disjoint `LF` orbits prior to
   hitting `A`; zero row-level memoization is possible without run/interval contraction or trie/DAG sharing.

**Stage 1 Gate:** `0` failures across all `18,030` extended BWTs and synthetic edge cases before Stage 2.

### Stage 2: Exact Held-Out Operation-Count Census & Floor Dissection (Standalone `#![forbid(unsafe_code)]` Rust)

On the `116` held-out Wikidata blocks, measure exact fully-charged operation counts (zero timing in Stage 2):

- **Chase arms (baseline `C0`: `w5` = `13,561,102` single-step `Λ⁻¹` moves):**
  - `C1` (Whole-band `FL`-unary contraction): `r_w2_fl_unary`, `build_fl_unary` (`<= r_w2`), `jumps_c1`,
    `saved_moves_c1`, `max_chain_fl`.
  - `C2` (`C1` + span-deferred wavefront group jumping `J_span`): `group_steps`, `split_elem_ops`,
    `total_c2 = group_steps + split_elem_ops`.
  - `C3` (Bounded-split `K`-piece `FL` contraction, `K = 2, 4`, iterative composition up to fixed point or `<= K`
    pieces/band): `pieces_k`, `build_ops_k`, `jumps_k`, `total_c3 = build_ops_k + jumps_k`.
  - Exact move-class floor partition of all `13.56M` moves: (a) whole-band `FL`-unary, (b) non-unary
    span-contained (multi-seed `s >= 2`), (c) singleton non-unary (`s = 1`), (d) actual multi-seed split or hit.
- **Spelling & suffix-sharing arms (baseline `S0`: `w5` two-ended fused = `23,573,168` `LF` steps):**
  - `S1` (Width-`>= 2` `LF`-unary contraction): `r_w2_lf_unary`, `build_ops_s1`, `jumps_s1`, `factor_bytes_s1`.
  - `S2` (All-run `LF`-unary contraction — both eager `O(r)` and demand-driven lazy visited-run count
    `V_lf_visited`, `jumps_s2`, `total_s2_lazy = V_lf_visited + jumps_s2`, `factor_bytes_s2`, plus fused with
    two-ended chase reuse `S2_fused`).
  - `S3` (Forward `FL`-unary spelling of the `741,512` runs via `C1` jumps + `S3_group` span-deferred forward
    batching of adjacent derived runs sharing initial `F`-bands): `jumps_s3`, `group_ops_s3`.
  - **Combinatorial lower-bound census on `V` (`422,682` words):** exact sizes of uncompacted suffix trie
    `|T_suf(V)|`, compacted suffix trie `|T̃_suf(V)|`, uncompacted prefix trie `|T_pre(V)|`, compacted prefix
    trie `|T̃_pre(V)|`, distinct `L`-runs visited in `S0`, and distinct `F`-bands visited in `S3`.

**Frozen Stage 2 -> Stage 3 Go/No-Go Gate:**
Let `W_best` be the minimum total charged logical transition operations (`jump_table_build + chase_ops +
spell_ops`, excluding the `O(r)` run-table setup shared with `w5`) among exact zero-unsafe mechanisms `(C*, S*)`.

- **GO to Stage 3 (paid constructor build + timing)** iff EITHER:
  1. `chase_ops <= 6,000,000` (`<= 0.45×` `w5`'s `13.56M`) **AND** `W_best <= 18,000,000` (`<= 0.49×` `w5`'s
     `37.13M`, establishing a credible path to beat `v4d` in paid wall time); **OR**
  2. `W_best <= 13,530,000` (`OpenCells` logical-operation parity).
- **STOP at Stage 2 (Scoped Floor Obstruction)** otherwise: if no exact monochromatic-jump + suffix-sharing
  mechanism clears the Go gate (even after inspecting the Stage 2 census for any distinct bounded rescue within
  the monochromatic-jump family), do NOT spend budget on a doomed wall-timing harness; instead record the
  exact theorems, exhaustive oracle, held-out floor dissection, and scoped obstruction proving what bounds
  boundary-seeded constructors above `OpenCells` (`13.53M`).

### Stage 3: Paid Online Constructor Implementation & Matched Timing (Conditional on Stage 2 GO)

If Stage 2 passes GO:
- Implement `j6_composed_rle_u8` (`#![forbid(unsafe_code)]`) inside this standalone crate, reusing `v4d`, `w5`,
  and `ctrl_open_fwd_4lane` untouched as matched controls. Charge ALL discovery, run/jump-table construction,
  chase, word spelling/sharing/interning, `derived_select_rle_u8` emission, peak scratch, and `consume_rle_u8`.
- Exactness gate: 15/15 routing fixtures, 14/14 synthetic, 24/24 guards, 117/117 train + 116/116 held-out blocks.
- Train-split engineering (at most 3 distinct iterations), then held-out comparison pinned to one core
  (`taskset -c 0`), `7` interleaved order-reversed repeats, `WARM` and `EVICT64`, baseline and
  `-C target-cpu=native` (validity: `ctrl_open_fwd_4lane` `C+E` `max/min <= 1.25`; at most 1 retry per VOID cell):
  - **Rule A (Constructor Record):** `j6` median `C+E <= 0.90× v4d` and `< w5` in all VALID cells.
  - **Rule B (Paid Break-Even):** `j6` median `C+E <= 1.00× ctrl_open_fwd_4lane` in all VALID cells.
  - **Rule C (Guards):** `guard_runs` `C+E <= 1.05× ctrl4`; `guard_random` declined; `guard_text` reported honestly.

## 4. Scope Boundaries and Finite Budget

- Standalone files only under `research/permutation-constructor-probes/monochromatic-composed-jumps/` and one
  append-only receipt at `frontier/atlas/constructors/2026-12-06-monochromatic-composed-jumps.md` plus delta.
- Zero edits to `src/`, root `Cargo.*`, `bench/`, `frontier/atlas/catalog.json`, or `bench/workstation-queue.txt`.
- No workstation queue submission, no spending, no production adoption claim.
