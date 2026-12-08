# Registration: 1-lane `FlatCsr32` / 32-byte chunk Pareto frontier, `k = 4` interval boundary, and cross-corpus generality of single-interval `k`-gram BWT first-return maps

Frozen on 1 December 2026 on `origin/master` `851055cd49b7b517355f3f8f6511333371da1a3c` before any implementation, corpus build, or timing measurement. Claim: `permutation-product-discovery`.

## Primary sources and unanswered questions

The preceding prebuilt consumer study ([`2026-12-01-kgram-4lane-consumer-diagnosis.md`](../../../frontier/atlas/products/2026-12-01-kgram-4lane-consumer-diagnosis.md), probe `kgram-4lane-consumer-bench`) established on the 116 held-out primary Wikidata blocks (`104,398,845` B) that:

- Multi-lane interleaving regresses monotonically on long variable-trip `top_3gram` words (`90.99% > 16 B`, `41.51% > 32 B`), while 32-byte inline slots cure 4-lane traversal on shorter-word `top_2gram` (`86.81% <= 32 B`);
- Single-lane **`top_3gram_flat_1lane`** (`4 B/anchor` edges + `8 B/word` packed `(len, start)` `u64` spans + padded `spelling`, 16-byte chunk loop, `36.83 MB`) beats 4-lane RePair `F4a` (`51.09 MB`) in all four VM cells with zero repeat overlap (`25.74 / 27.28 ms` warm, `40.20 / 41.30 ms` cold vs `F4a` `29.18 / 30.31 ms` warm, `44.04 / 44.26 ms` cold) with zero RePair grammar pass;
- Single-lane **`top_3gram_direct64_1lane`** (`8 B/anchor` packed `u64` edges, `44.77 MB`) reaches `23.01–23.82 ms` warm (`0.786–0.789x` `F4a`) but slows to `49.18–49.75 ms` cold due to doubled edge traffic (`22.66` vs `11.33 MB`).

Two sharp, distinct product-discovery questions remain unanswered:

1. **Q1 — Pushing the 1-lane `FlatSpan` Pareto frontier on held-out Wikidata (`116` blocks, `104,398,845` B):**
   - **Q1a (`FlatCsr32` + 32-byte chunk copy on `top_3gram`):** Because deduplicated words sit contiguously inside `spelling`, `start = off[w]` and `len = off[w + 1] - start` require only a **`4 B/word` CSR offset array `off: Vec<u32>`** of length `|V| + 1` instead of `8 B/word` `spans: Vec<u64>`. This halves the word directory (`3.38 -> 1.69 MB`, ~`14.5 KiB/block`, L1d-resident), eliminates shift/mask unpacking, and trims total `top_3gram` bytes from `36.83 MB` to ~`35.14 MB`. Furthermore, `top_3gram` emits `90.99%` words `> 16 B` and `78.48%` in `17..=64 B` (mean `36.86 B`), yet `kgram-4lane-consumer-bench` copied 16 bytes per iteration. Testing 32-byte chunk emission (`c32`, matching AVX2 YMM width on `-C target-cpu=native` with zero multi-lane register spill penalty) alongside `c16` across `FlatSpan`, `FlatCsr32`, and `DirectSpan64` isolates the exact contribution of CSR directory halving versus 32-byte copy width.
   - **Q1b (`k = 4` contiguous BWT interval boundary on Wikidata):** Does stepping from `k = 3` (`top_3gram`, `2.72%` density, `U_1/n = 16.97%`) to `k = 4` (`top_4gram`, `A = I(top_4gram) U {orig_ptr}`) further cut visits and consumer wall time while remaining non-transcript (`U_1/n <= 25.0%` and `total_B <= top_3gram_flat_c16_1lane`), or does `top_4gram` cross the transcript phase transition (as `prefix_1p5pct` did at `U_1/n = 34.45%`)?

2. **Q2 — Cross-corpus generality falsifier (`docs_md`, `src_rs`, `repo_json` from pinned `text_knee` commit `2fed5f184bf66ddaa50c72779a126dafe7811eef`):**
   Every `k`-gram return-map measurement to date has used Wikidata JSON only. Before constructor-golf invests in an online `top_kgram` `FlatCsr32` builder, we test whether single contiguous `k`-gram BWT intervals (`k in {1, 2, 3, 4}`) generalize beyond Wikidata to:
   - Natural-language Markdown prose (`docs_md`, `11,480,438 B` raw, `base_bz2_sha256 = ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a`),
   - Rust source code (`src_rs`, `9,155,172 B` raw, `base_bz2_sha256 = dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b`),
   - Non-Wikidata repository JSON (`repo_json`, `9,485,590 B` raw, `base_bz2_sha256 = d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657`).
   Because most prose and code blocks are refused by Open and fall back to dense `Segmented` walks (`1.00 * n` dependent loads), we compare `k in {1, 2, 3, 4}` `FlatCsr32` (1-lane, `c32`) and `top_2gram_inline32_4lane` directly against **both** `ctrl_dense_bwt_walk` (`mibz2::bwt::walk`, exact dense `T`-vector walk) and `ctrl_open_fwd_4lane` (`l_le_16` anchors), measuring both exact structural compactness (`U_1/n`, `total_B / n`, visits, `r/n` Open-admission share) and warm/cold consumer wall times.

3. **Q3 — Exact CSR byte-saving invariant and disassembly audit:**
   Verify on every synthetic and real block across all four corpora that for identical trailing pad `K`, `FlatSpan.dict_bytes - FlatCsr32.dict_bytes == 4 * (|V| - 1)` (zero violations), and audit `objdump -d` disassembly of `consume_flat_c16`, `consume_flat_c32`, `consume_csr32_c16`, `consume_csr32_c32`, and `consume_direct64_c32` for hot-loop `memcpy` calls, stack spill ops `(%rsp)`, and native AVX2 `%ymm` instructions.

## Contract, scope, and non-claims

- Standalone probe crate under `research/permutation-product-probes/kgram-flat-frontier/` (`#![forbid(unsafe_code)]`, public `mibz2` API only, zero edits to `src/`, root `Cargo.*`, `bench/`, or `frontier/atlas/catalog.json`, zero workstation runs).
- Prebuilt consumer and structural measurement only: offline construction time is reported separately per arm, never conflated with online construction or decoder adoption.
- **Exactness contract:** Exact first-return map of `p = FL` on anchor set `A` containing `orig_ptr`, emitting source bytes `F[x] = L[FL[x]]` in exact cyclic order from `orig_ptr` (repeating periodic orbits to length `n`). Every arm must pass 100% byte identity against `mibz2::bwt::walk` on:
  - A synthetic exactness suite covering `n = 1`, `n = 2`, periodic `(abac)^4` and `(abac)^64`, `run_heavy`, `json_rep`, `dense_lcg`, and `long_boundary` (`1..96 B` words up to every boundary) across all anchor masks (`l_le_16`, `top_1gram`, `top_2gram`, `top_3gram`, `top_4gram`) and all consumer layouts (`inline16_orig`, `inline32_c32`, `flat_c16`, `flat_c32`, `csr32_c16`, `csr32_c32`, `direct64_c16`, `direct64_c32`), with `0xA5` poison prefill;
  - Every single block × arm cell across all four real corpora (`116` held-out Wikidata blocks + all blocks of `docs_md`, `src_rs`, `repo_json`) before any timing repeat begins.
- **Full byte accounting (every table, sentinel, metadata word, and trailing pad byte charged):**
  - `ctrl_dense_bwt_walk`: `4 * n` bytes (`TVector` `u32` array, `n` entries; no extra dictionary);
  - `inline16_orig`: `4 * edges.len() + 4 * extra.len() + 16 * inline16.len() + lens.len() + spelling.len() + lane_meta_bytes`;
  - `inline32_c32`: `4 * edges.len() + 4 * extra.len() + 32 * inline32.len() + lens.len() + spelling.len() + lane_meta_bytes` (`spelling` includes `+32 B/block` pad);
  - `flat_c16` / `flat_c32`: `4 * edges.len() + 4 * extra.len() + 8 * spans.len() + spelling.len()` (`spelling` includes `+16 B` or `+32 B` trailing pad per block);
  - `csr32_c16` / `csr32_c32`: `4 * edges.len() + 4 * extra.len() + 4 * offsets.len() + spelling.len()` (`offsets.len() == |V| + 1`, `spelling` includes `+16 B` or `+32 B` trailing pad per block);
  - `direct64_c16` / `direct64_c32`: `8 * edges64.len() + fallback_bytes + spelling.len()` (`spelling` includes `+16 B` or `+32 B` trailing pad per block; falls back cleanly to unpacked arrays if `m >= 2^24` or `spelling.len() >= 2^20` or `max_len >= 2^20`, counted in `wide_blks`).
- **No transcript hiding:** Every arm deduplicates return words honestly and reports exact `U_1` (1-use word bytes), `U_1 / n`, `|V|`, `struct_B`, `dict_B`, and `total_B`.

## Frozen arm matrices

### Part 1 — Held-out Wikidata (`116` primary blocks, `104,398,845` B): 13 arms

| # | Arm | Anchor family | Layout / chunk width | Lanes |
|---:|---|---|---|---:|
| 1 | `ctrl_open_fwd_4lane` | `l_le_16` | `inline16_orig` | 4 |
| 2 | `ref_f4a_orig_4lane` | RePair `F1b_repair_unb` (`tau=2`, unb) | `inline16_orig` | 4 |
| 3 | `top_3gram_flat_c16_1lane` | `I(top_3gram) U {orig_ptr}` | `flat_c16` (continuity baseline) | 1 |
| 4 | `top_3gram_flat_c32_1lane` | `I(top_3gram) U {orig_ptr}` | `flat_c32` | 1 |
| 5 | `top_3gram_csr32_c16_1lane` | `I(top_3gram) U {orig_ptr}` | `csr32_c16` | 1 |
| 6 | `top_3gram_csr32_c32_1lane` | `I(top_3gram) U {orig_ptr}` | `csr32_c32` | 1 |
| 7 | `top_3gram_direct64_c16_1lane` | `I(top_3gram) U {orig_ptr}` | `direct64_c16` (continuity baseline) | 1 |
| 8 | `top_3gram_direct64_c32_1lane` | `I(top_3gram) U {orig_ptr}` | `direct64_c32` | 1 |
| 9 | `top_4gram_flat_c16_1lane` | `I(top_4gram) U {orig_ptr}` | `flat_c16` | 1 |
| 10 | `top_4gram_csr32_c32_1lane` | `I(top_4gram) U {orig_ptr}` | `csr32_c32` | 1 |
| 11 | `top_4gram_direct64_c32_1lane` | `I(top_4gram) U {orig_ptr}` | `direct64_c32` | 1 |
| 12 | `top_2gram_csr32_c32_1lane` | `I(top_2gram) U {orig_ptr}` | `csr32_c32` | 1 |
| 13 | `top_2gram_inline32_4lane` | `I(top_2gram) U {orig_ptr}` | `inline32_c32` | 4 |

### Part 2 — Cross-corpus panel (`docs_md`, `src_rs`, `repo_json`, all blocks `n >= 1024`): 8 arms per corpus

| # | Arm | Anchor family | Layout / chunk width | Lanes |
|---:|---|---|---|---:|
| 1 | `ctrl_dense_bwt_walk` | all `n` rows (`TVector`) | `mibz2::bwt::walk` | 1 |
| 2 | `ctrl_open_fwd_4lane` | `l_le_16` | `inline16_orig` | 4 |
| 3 | `top_1gram_csr32_c32_1lane` | `F_bucket(top_1gram) U {orig_ptr}` | `csr32_c32` | 1 |
| 4 | `top_2gram_csr32_c32_1lane` | `I(top_2gram) U {orig_ptr}` | `csr32_c32` | 1 |
| 5 | `top_2gram_inline32_4lane` | `I(top_2gram) U {orig_ptr}` | `inline32_c32` | 4 |
| 6 | `top_3gram_csr32_c32_1lane` | `I(top_3gram) U {orig_ptr}` | `csr32_c32` | 1 |
| 7 | `top_3gram_direct64_c32_1lane` | `I(top_3gram) U {orig_ptr}` | `direct64_c32` | 1 |
| 8 | `top_4gram_csr32_c32_1lane` | `I(top_4gram) U {orig_ptr}` | `csr32_c32` | 1 |

## Corpora, builds, execution, and validity gate

- **Wikidata corpus:** Rebuilt from `origin/bench-data` (`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`) via `bench/wikidata.py`, exact SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`431` blocks, `233` primary `1/64 <= r/n < 0.21`; frozen held-out last `116` primary blocks = `104,398,845` B).
- **Text panel corpora:** Rebuilt deterministically from pinned commit `2fed5f184bf66ddaa50c72779a126dafe7811eef` using `bench/text_knee.py::build_text_panel`, verified against the three pinned `base_bz2_sha256` digests (`docs_md`, `src_rs`, `repo_json`). All blocks with `n >= 1024` are included in the corpus timing pass; any trailing runt block with `n < 1024` is checked for exactness and reported separately.
- **Builds:** Both **baseline x86-64** (`cargo build --release`) and **`-C target-cpu=native`** (`RUSTFLAGS="-C target-cpu=native" cargo build --release`).
- **Execution:** Pinned single-threaded to CPU 0 (`taskset -c 0`), reusable `out` buffer (`n + 32` B), **7 interleaved order-reversed repeats** (forward arm order on even repeats, reversed on odd repeats) under both:
  - **Warm:** untimed per-block warm-up immediately before timing block `i`, summed over all blocks in the corpus;
  - **Cold/streaming:** 64 MiB cache-eviction sweep (`> 45 MiB` L3) immediately before timing the full corpus pass.
- **Contention validity gate:** Log `/proc/loadavg` at start, each repeat, and end. On Wikidata, require `ctrl_open_fwd_4lane` repeat `max / min <= 1.25` in both warm and cold modes; on each text-panel corpus, require `ctrl_dense_bwt_walk` repeat `max / min <= 1.25` in both warm and cold modes. Any run failing this gate is retained as **VOID (contended)** and never used to claim a witness.
- **Time budget:** `<= 600 s` total timing wall across valid runs (plus build/corpus prep).

## Frozen decision rules (C2: never relaxed after data)

1. **Q1a (`FlatCsr32` / `c32` Pareto improvement on Wikidata `top_3gram`):**
   A `top_3gram` 1-lane variant earns **VERIFIED PARETO IMPROVEMENT OVER `top_3gram_flat_c16_1lane` (PASS)** iff:
   - 100% byte-exact on all synthetic and held-out checks, `wide_blks = 0`, and uncontaminated control spread (`<= 1.25x`);
   - Full charged representation bytes `<= top_3gram_flat_c16_1lane` and `U_1 / n <= 25.0%`;
   - Median wall `<= 0.97x` of `top_3gram_flat_c16_1lane` with zero `min..max` repeat overlap in **both** warm and cold modes across **both** baseline and native builds (reporting explicitly whether cold median clears `< 38.0 ms`).
2. **Q1b (`top_4gram` non-transcript boundary & consumer test on Wikidata):**
   `top_4gram_csr32_c32_1lane` (or `top_4gram_flat_c16_1lane`) earns **VERIFIED NON-TRANSCRIPT `k = 4` WITNESS (PASS)** iff:
   - 100% byte-exact, `wide_blks = 0`, and uncontaminated control spread (`<= 1.25x`);
   - Non-transcript compactness gate: `U_1 / n <= 25.0%` AND full representation bytes `<= top_3gram_flat_c16_1lane`;
   - Median wall strictly faster (`< 1.00x`, zero `min..max` repeat overlap) than `top_3gram_flat_c16_1lane` in **both** warm and cold modes across **both** baseline and native builds.
   Otherwise record an explicit scoped verdict distinguishing transcript-wall failure (`U_1 / n > 25%`), byte growth, or consumer slowdown.
3. **Q2 (Cross-corpus generality falsifier — evaluated independently per corpus `docs_md`, `src_rs`, `repo_json`):**
   On a given corpus, an arm `k in {1, 2, 3, 4}` earns **VERIFIED CROSS-CORPUS NON-TRANSCRIPT `k`-GRAM WITNESS (PASS)** iff:
   - 100% byte-exact on every block and uncontaminated `ctrl_dense_bwt_walk` spread (`<= 1.25x`);
   - Non-transcript compactness gate: `U_1 / n <= 25.0%` AND `total_B <= 0.60 * n`;
   - Consumer speed gate: median wall `<= 0.50x` of `ctrl_dense_bwt_walk` (zero `min..max` overlap) AND `<= 0.65x` of `ctrl_open_fwd_4lane` (zero `min..max` overlap) in **both** warm and cold modes across **both** baseline and native builds.
   If no `k in {1, 2, 3, 4}` passes on a corpus, record a **SCOPED CROSS-CORPUS OBSTRUCTION** identifying the exact failing axis (`U_1/n`, `total_B / n`, or consumer speed).
4. **Q3 (Exact CSR byte identity & disassembly):**
   `FlatSpan.dict_bytes - FlatCsr32.dict_bytes == 4 * (|V| - 1)` holds with `0` violations across every synthetic and real block (for matching chunk pad `K`), and hot loops of `flat_c16`, `flat_c32`, `csr32_c16`, `csr32_c32`, and `direct64_c32` contain `0` `memcpy` calls.
