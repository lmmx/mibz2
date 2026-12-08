# Constructor Receipt: Monochromatic Composed Jumps & the Boundary-Seeded Acquisition Floor

- **Date:** 2026-12-06. **Investigation:** `permutation-constructor-golf--monochromatic-composed-jumps`
  (mechanism `monochromatic-band-composed-jump-constructor`, session `2dba44ba9022`).
- **Target product:** Exact derived column (`derived_select_rle_u8`) and word dictionary (`FlatSpanMap`) on
  `A = I(top_3gram) ∪ {orig_ptr}` (campaign Lead 3; follow-up to
  [`2026-12-06-bwt-direct-return-boundaries.md`](../products/2026-12-06-bwt-direct-return-boundaries.md)
  and `#2578` `w5`).
- **Kind:** Exact structural theorems + exhaustive small oracle + held-out operation-count census + scoped
  floor obstruction. Unpriced (no `frontier/atlas/catalog.json` row, no wall timing, no `src/` or `bench/`
  change).
- **Disposition:** **STOP AT STAGE 2 (FROZEN GO/NO-GO GATE FAIL — SHARP MECHANISM SPLIT & SCOPED FLOOR
  OBSTRUCTION).**
- **Frozen registration:** commit `593b600a3767d91ffbc90b71e936eca8743acb15`,
  [`registration.md`](../../../research/permutation-constructor-probes/monochromatic-composed-jumps/registration.md)
  (SHA-256 `044fc9e0…c510`), base `origin/master` `f51d6b71`.
- **Record & artifacts:** [`INVESTIGATION.md`](../../../research/permutation-constructor-probes/monochromatic-composed-jumps/INVESTIGATION.md),
  [`check_jumps.py`](../../../research/permutation-constructor-probes/monochromatic-composed-jumps/check_jumps.py),
  standalone `#![forbid(unsafe_code)]` Rust crate
  [`src/main.rs`](../../../research/permutation-constructor-probes/monochromatic-composed-jumps/src/main.rs)
  (`cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings` clean; binary SHA-256
  `d98a112e…d473`), `findings.tsv`, `data/stage1_oracle.json`, `data/stage2_heldout.tsv`,
  `data/stage2_heldout.log`, `data/stage2_train.tsv`, `data/stage2_train.log`, `data/env.txt`,
  `data/SHA256SUMS`.
- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data` (`a0692452`), SHA-256 `82f65ace…9915`; `233`
  Open-admitted blocks (byte-identical admission to `#2561` / `#2578`; primary held-out = last `116` blocks,
  `104,398,845` B; train replication = first `117` blocks, `105,298,817` B).

## 1. Exact Structural Theorems & Exhaustive Oracle (`Stage 1`: `0` Failures)

Checked exhaustively over all `18,030` extended BWTs in `{a,b}^{1..12}` and `{a,b,c}^{1..8}` (`180,206`
context cases, `331,519` derived runs, `44,346` full-coverage cases, `97,795` `FL`-unary and `632,804`
`LF`-unary edges, `49,575` `FL` and `149,261` `LF` periodic cycles, `1,078` multi-seed group jumps) plus
`130` explicit `orig_ptr` / periodic / Sturmian / multi-cycle cases (`0` failures):

1. **Theorem 1 (Whole-Band `FL`-Unary Contraction — `C1`):** `B_m ->_FL B_{m'}` (`R_m ⊆ B_{m'}`, `R_m ∩ A = ∅`)
   is width-monotone (`ℓ_m <= ℓ_{m'}`), `O(r_w2)` with `0` splits, handles `A`-disjoint periodic cycles, and
   preserves exact hits, depths, touch stops, deaths, and chase words.
2. **Theorem 2 (Span-Deferred Wavefront Group Jumping — `C2`):** Representing a sorted seed group inside `B_m`
   as `(band, base, rel_offsets)` advances all `s` seeds in `O(1)` (`0` per-seed writes) whenever the
   translated span stays inside a single `F`-band disjoint from `A`.
3. **Theorem 3 (Dual `LF`-Unary Contraction & Seed/Non-Unary Duality — `S2`):** Every width-1 `L`-run outside
   `A` is `LF`-unary (`B_j ⊆ R_{j'}`); a width-`>= 2` `L`-run with `B_j ∩ A = ∅` is `LF`-non-unary iff `B_j`
   contains an `L`-run boundary (a step-0 surviving seed or step-0 hit).
4. **Theorem 4 (Bijective Orbit Disjointness of `LF` Spelling):** Representative backward `LF` walks for the
   `r_D` derived runs are pairwise vertex-disjoint in `[0, n)` — zero row-level sharing is possible.
5. **Theorem 5 (Universal `L`-Run Coverage of Derived-Run Spelling):** For any extended BWT and anchor set `A`,
   the `L`-runs visited by backward `LF` spelling of derived-run first anchors equal **precisely** all `L`-runs
   intersecting `A`-hitting cycles (`100.00%` of all `r` `L`-runs on every single-cycle BWT).

## 2. Held-Out Wikidata Operation-Count Census (`116` Blocks, `104,398,845` B)

Exactness **PASS** on `116/116` held-out (`117/117` train) blocks byte-identical to `mibz2::bwt::walk`, with
exact 12-integer parity to `#2578` `w5` (`r = 7,508,693`, `r_w2 = 2,204,908`, `surv_S1 = 1,619,933`,
`C0 = 13,561,102`, `r_d_bands = 741,512`, `|V| = 422,682`, `dict_bytes = 22,113,560`, `S0_fused = 23,573,168`).

| Arm / floor quantity | Build / lazy unary | Transition + split ops | Total charged ops | vs baseline | vs `OpenCells` (`13.53M`) |
|---|---:|---:|---:|---:|---:|
| Chase `C0` (`w5` single-step `Λ⁻¹`) | `0` | `13,561,102` | `13,561,102` | `1.000× C0` | `1.002×` |
| Chase `C1` (whole-band `FL`-unary, `67.07% r_w2`, max `73`) | `2,204,908` | `10,120,581` | `12,325,489` | `0.909× C0` | `0.911×` |
| **Chase `C2` (pure span-deferred wavefront, `0` build)** | **`0`** | **`6,139,950`** | **`6,139,950`** | **`0.453× C0`** | **`0.454×`** |
| Chase `C1 + C2` combined | `2,204,908` | `5,463,438` | `7,668,346` | `0.565× C0` | `0.567×` |
| Chase `C3 K = 2` / `K = 4` bounded-split | `8.72M` / `10.62M` | `7.45M` / `6.17M` | `16.17M` / `16.78M` | `1.19×` / `1.24× C0` | **WORSE** |
| Spelling `S0` (`w5` two-ended chase-fused `LF`) | `0` | `23,573,168` | `23,573,168` | `1.000× S0` | `1.742×` |
| Spelling `S1` (width-`>=2` `LF`-unary, fused) | `2,204,908` | `15,119,913` | `17,324,821` | `0.735× S0` | `1.280×` |
| **Spelling `S2` (all-run `LF`-unary `92.93% r`, fused, dedup lazy)** | **`6,864,978`** | **`8,599,088`** (`5.69M` non-u + `2.90M` rep) | **`15,464,066`** | **`0.656× S0`** | **`1.143×`** |
| Spelling `S2_group` pure / `+S2_all` fused | `0` / `7,508,693` | `26.93M` / `11.21M` | `26.93M` / `18.72M` | `1.14×` / `0.79× S0` | `1.99×` / `1.38×` |
| Spelling `S3` forward `FL`-unary / `S3_group` | `2,204,908` | `26.77M` / `21.20M` | `28.97M` / `23.40M` | `1.23×` / `0.99× S0` | `2.14×` / `1.73×` |
| **Best combined `W_best = C2 + S2_fused_dedup`** | **`6,864,978`** | **`14,739,038`** | **`21,604,016`** | **`0.582× w5` (`37.13M`)** | **`1.597×` (FAIL)** |
| Theorem 5 `L`-run coverage (`S0` distinct `L`-runs) | — | — | **`7,508,693 / 7,508,693`** | **`100.00% of r`** | train `100.00%` |
| Uncompacted / compacted suffix trie `T_suf(V)` | — | — | `15,367,617` / `597,081` | `0.147 n` / `1.41× |V|` | `1.136×` (uncomp.) |
| Uncompacted / compacted prefix trie `T_pre(V)` | — | — | `13,388,015` / `627,545` | `0.128 n` / `1.48× |V|` | `0.989×` (uncomp.) |

*(4-way exact partition of `C0 = 13.56M`: `50.48%` whole-band `FL`-unary, `21.93%` non-unary multi-seed
span-contained, `7.52%` non-unary singleton, `20.06%` multi-seed split/hit. Train replication `117` blocks:
`C2 = 6.01M`, `S2_fused_dedup = 15.30M`, `W_best = 21.30M`.)*

## 3. Verdict, Scope, and Next Direction

- **Sharp split:** Monochromatic span-deferred wavefront jumping (`C2`) **does** remove the `13.56M` chase
  pair-update floor (`13.56M -> 6.14M`, `-54.7%`, zero jump-table build). **However**, **Theorem 5** forces
  `100.00%` of all `r = 7.51M` `L`-runs to be visited during derived-run spelling (`6.86M` unique unary runs
  even after two-ended chase reuse), which together with `5.69M` non-unary `LF` departures and `2.90M` repeated
  unary jumps creates an irreducible **`15.46M` spelling floor** (hard lower bound `12.56M` even with zero-cost
  repeat jumps; uncompacted `|T_suf(V)| = 15.37M`, `|T_pre(V)| = 13.39M`). Combined `W_best = 21.60M` fails
  both frozen Stage 2 Go gates (`<= 18.0M` and `<= 13.53M` `OpenCells` parity), sitting at `1.597× OpenCells`
  and `1.801× v4d` (`12.00M` elimination steps) before run-table setup, interning, or `22.11 MB` spelling writes.
- **Scoped obstruction:** Any boundary-seeded constructor (using `FL`/`LF` monochromatic jumps, span-deferred
  grouping, or bounded-split `K <= 4` contraction) that first acquires `L_D`'s `741k` runs and then spells the
  full `422k`-word (`22.11 MB`) return-word dictionary is bounded above `OpenCells` (`13.53M`).
- **What escapes this obstruction:** Avoiding full-dictionary `L`-run spelling — e.g., selective/partial
  contraction (short/hot words only, `OpenCells` fallback on the long tail), L2-resident algebraic DAG
  elimination (`v4d`-family), or multi-context amortisation that avoids emitting `FlatSpanMap`'s `22.11 MB`
  explicit spelling table per single context.
