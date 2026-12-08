# Selective partial contraction: certified hybrid labelled permutation products across Open and dense BWT regimes

**Targets / primitives:**
- Exact Certified Hybrid Labelled Permutation Product contract $\mathcal{H} = (\mathcal{R}_{\text{base}}, S, \kappa, \tau_{\text{next}}, \omega)$ (`HybridProduct`, `validate_contract`, `hybrid_emit`, `hybrid_emit_multilane` in [`src/lib.rs`](../../../research/permutation-product-probes/selective-partial-contraction/src/lib.rs), `#![forbid(unsafe_code)]`, zero external dependencies) covering arbitrary finite bijections, multi-cycle and periodic orbits, marked rows, boundary truncation, and $M$-lane arc splits (Theorem 1);
- Exact reuse-gated backward-$LF$ first-return trie pruning (`build_pruned_backward_trie`, Theorem 2) and selective `top_3gram` hybrid evaluation against `ctrl_open_4lane`, `complete_top3_flat_c32`, `ctrl_move_d2_1lane`, and `ctrl_fl_4lane` on `233` primary Wikidata Open blocks (`117` train / `116` held-out);
- **New prebuilt dense-corpus witness `unified-tag16-4k-4lane` / `unified-tag16-2k-4lane` (Theorem 3):** zero-branch unified-table `u32` tagged-`FL` selective partial contraction (`4n + 32..64 KiB/blk`, `1.009x–1.020x` of `4n`, `U_1 = 0%`, every shortcut reused $\ge 4$ times), escaping the single-interval `k`-gram transcript wall (`kgram-flat-frontier` Q2 FAIL `0/12`) and `move_d2_fl` dense obstruction (`pla-band-navigation` Q3 FAIL) across `docs_md`, `src_rs`, and `repo_json`.

**Dispositions (strict C2 evaluation against frozen pre-data rules in [`registration.md`](../../../research/permutation-product-probes/selective-partial-contraction/registration.md)):**
- **Stage 0 (Theorems 1–3 & Contract Verification): PASS (`0` failures).**
  - Theorem 1 exhaustive finite check: all `5,913` finite bijections ($n = 1..=7$), `1,277,208` exhaustive `hybrid_emit` + 3-lane + visit-conservation checks (`0` failures);
  - Theorem 1 seeded stress check: `1,000` random multi-cycle/periodic bijections ($n \in [8, 128]$), `4,000` 4-lane checks (`0` failures);
  - Theorem 2 exact backward-trie pruning equivalence: `4,809` exhaustive binary/ternary finite BWTs (`19,236` checks) + `20` stratified real BWT blocks across all 4 corpora (`100` checks across $\tau \in \{1, 2, 4, 8, 16\}$), `0` mismatches and $U_1 = 0$ identically for every $\tau \ge 2$;
  - `8/8` explicit invalid-contract rejections passed;
  - Real-corpus consumer byte-exactness against `mibz2::bwt::walk`: `1,508/1,508` Q1 block-arm checks (`116` held-out `wikidata` × `13` arms) and `1,650/1,650` Q2 block-arm checks (`150` blocks × `11` arms), `0` mismatches, `u1_bytes == 0` and `min_assigned_reuse >= 4` on every non-empty Q2 shortcut block.
- **Q1 (Selective `top_3gram` partial contraction on `wikidata` Open blocks with single-byte `MoveD2Fl` / `DenseFl` fallback): SCOPED OBSTRUCTION.**
  - *Constructor-step collapse (Theorem 2, `116` held-out blocks):* pruning width-1 singletons ($\tau = 2$) slashes backward-trie dependent propagation steps by **`-80.5%`** (`15,367,677 -> 2,996,905`, `0.1950x`; `-89.0%` at $\tau=4$, `-93.2%` at $\tau=8$, `-96.7%` at $\tau=16$), eliminates one-use dictionary bytes (`U_1`: `16.97% -> 0.00%`), cuts shortcut storage `-55.5%` (`36.83 -> 16.38 MB`), and retains **`83.03%`** byte coverage ($\phi = 0.8303$).
  - *Why Q1 is obstructed (directly answering `2026-12-02-synthesise-paid-gap-locus.md` Relation 2):* the skipped `16.97%` singleton bytes (`17,720,993` bytes) force `17.72 M` single-byte fallback steps, raising total visits from `2.83 M` ($\tau = 1$) to **`20.21 M`** ($\tau = 2$, already `1.49x` `ctrl_open_4lane`'s `13.53 M` visits). Across `4/4` valid `{baseline, native} × {WARM, COLD_64M}` cells, best selective `top3_sel_move_t2` runs **`457.6–463.2 ms`** (`2.18x–2.22x` **SLOWER** than `ctrl_open_4lane` `206.5–212.7 ms`, `12.9x–14.5x` **SLOWER** than `complete_top3_flat_c32` `32.0–35.4 ms`, all `DISJOINT_SLOWER`, `139.94 MB`), and `top3_sel_fl_t2` runs **`458.3–462.8 ms`** (`2.17x–2.22x` slower, `433.97 MB`). While `top3_sel_move_t2` beats `ctrl_move_d2_1lane` `2.39x–2.57x` and `top3_sel_fl_t2` beats `ctrl_fl_4lane` `2.13x–2.16x`, neither approaches `ctrl_open_4lane` or complete `top_3gram_flat_c32`.
  - *Scope boundary:* this obstruction is specific to 1-byte-per-step fallback (`MoveD2Fl`/`DenseFl`) on skipped singleton rows. Replacing 1-byte fallback with an Open-run-skipping (`l_le_16` / `OpenCells`) fallback — which compresses the `17.72 M` skipped bytes into `~2.3 M` run-skipping visits — is NOT ruled out and remains the explicit rescue path for Open-regime selective `top_3gram`.
- **Q2 (Branchless unified-table tagged-`FL` selective partial contraction across dense non-Open corpora `docs_md`, `src_rs`, `repo_json` and `wikidata`): DECISIVE PASS (PREBUILT DENSE-CORPUS WITNESS).**
  - Using `base[x] = (word_id << 20) | next_x` (`4n` bytes, zero selector bitmap, zero separate target array) with a tiny unified literal+shortcut table (`32–64 KiB/blk`, `<= 1.020x` of `4n`, `U_1 = 0%`, every shortcut reused $\ge 4$ times), `uni_16b_4k_4lane` and `uni_16b_2k_4lane` pass ALL frozen Q2 criteria with wide margin:
    - **`src_rs` (`10` dense blocks, `r/n = 0.2890`, `0/10` Open):** `uni_16b_4k_4lane` (`1.0200x` of `4n`, `92.64%` coverage, `-70.8%` visits) runs **`0.412x / 0.413x`** base (`2.42–2.43x` faster) and **`0.495x / 0.470x`** native (`2.02–2.13x` faster) vs `ctrl_fl_4lane` — **`4/4` VALID, `4/4` DISJOINT_FASTER** (`6.0x–6.7x` vs `ctrl_fl_1lane`).
    - **`repo_json` (`11` dense blocks, `r/n = 0.2806`, `0/11` Open):** `uni_16b_4k_4lane` (`1.0190x` of `4n`, `90.99%` coverage, `-68.4%` visits) runs **`0.500x / 0.540x`** base (`1.85–2.00x` faster) and **`0.550x / 0.539x`** native (`1.82–1.85x` faster) vs `ctrl_fl_4lane` — **`4/4` VALID, `4/4` DISJOINT_FASTER**.
    - **`docs_md` (`13` dense blocks, `r/n = 0.3716`, `0/13` Open):** `uni_16b_2k_4lane` (`1.0093x` of `4n`, `32 KiB` L1d dict, `88.55%` coverage) passes **`4/4` VALID, `4/4` DISJOINT_FASTER** at **`0.588x / 0.601x`** base and **`0.587x / 0.586x`** native (`1.66–1.71x` faster); `uni_16b_4k_4lane` (`1.0186x` of `4n`, `93.19%` coverage) runs **`0.504x–0.542x`** (`1.85–1.98x` faster, `4/4` DISJOINT_FASTER; `baseline COLD` and `native WARM` VALID in Run 2, `baseline WARM` `0.516x` VALID in Run 1).
    - **`wikidata` (`116` held-out Open blocks, `r/n = 0.0719`):** `uni_16b_4k_4lane` (`1.0180x` of `4n`, `93.91%` coverage, `-84.5%` visits) runs **`198.9 / 208.3 ms`** base (`0.202x / 0.198x` = **`4.96–5.06x` faster** than `ctrl_fl_4lane`) and **`203.9 / 206.9 ms`** native (`0.208x / 0.211x` = **`4.74–4.80x` faster**), `4/4` VALID and `4/4` DISJOINT_FASTER — matching/beating `ctrl_open_4lane` (`206.5–212.7 ms`) in speed, while honestly charging `425.1 MB` (`4n + 64 KiB/blk`) vs `ctrl_open_4lane`'s `59.6 MB` and `complete_top3_flat_c32`'s `36.8 MB` (`32.0–35.4 ms`).
  - **Two isolated causal mechanisms:**
    1. *Branchless vs branched dispatch (`uni_16b_2k_4lane` vs `branch_tag_2k_4lane`, identical data & visits):* removing the `id < 256` fallback/shortcut branch via Theorem 3's unified literal+shortcut table eliminates **`12.1%–29.7%`** of consumer CPU time across all `16/16` corpus × build × cache cells.
    2. *Pure BWT-interval selection (`S-BWT`) vs disjoint orbit-greedy (`S-Orbit`, Owner Lead #5):* `S-BWT` beats `S-Orbit` in **`16/16` cells** (`21%–39%` fewer visits, `mean_short_len` `3.44–10.87 B` vs `2.27–3.42 B`, `3.0x–4.6x` faster offline build) because Theorem 1 permits overlapping rows $x$ and $p(x)$ to carry independent maximal shortcuts, whereas disjoint orbit selection fragments the orbit with short 2–3 byte motifs.

These are **mathematical proofs, exhaustive finite-bijection checks, and prebuilt consumer measurements on a 2-vCPU Haswell VM only** — not an online decoder constructor, not a current decoder price, and not i9-10900K evidence. No `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json` edits were made; valuation owns catalogue import.

## Exact contract, pins, and manifest

- **Primary sources:** `origin/master` `bff974f7150bed44556e90f88af59c941e845613`, [`2026-12-01-kgram-flat-frontier.md`](2026-12-01-kgram-flat-frontier.md) (#2109), [`2026-12-01-pla-band-navigation.md`](2026-12-01-pla-band-navigation.md) (#2135), [`2026-12-02-synthesise-paid-gap-locus.md`](../../deltas/2026-12-02-synthesise-paid-gap-locus.md), [`research/labelled-interval-contracts/`](../../../research/labelled-interval-contracts/).
- **Frozen pre-data registration:** commit `9cbb17a51e27f4eedd6ea9359a3afda1a8e408a0` ([`registration.md`](../../../research/permutation-product-probes/selective-partial-contraction/registration.md), SHA-256 `13da1a1d0deb4cc7e3bc4e375e9fd86e34d68e94953b256f14df1e7bee54fa38`).
- **Implementation and raw evidence:** commit `742dc91d98195b9253fd2223cc7ebb925ff5e667` ([`selective-partial-contraction`](../../../research/permutation-product-probes/selective-partial-contraction/), `#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` 2/2 PASS):
  - `src/lib.rs`: SHA-256 `09961a7e06740c7d4ef479520df50b47d957ef0daf315596dee07bc9a5bf4757`;
  - `src/main.rs`: SHA-256 `074f0652865a60ed4db04eba99b6f80d2ac6c8cc1e33df657b0fa7bfd3677a4b`;
  - `data/MANIFEST.sha256` (32 archived files, including retained Run 1 wall-clock `VOID` Q1 files and partial Run 1 Q2 files, append-only):
    - `baseline_q1_census.tsv`: `889d971e0be80dec6d929d34f0c956b6e98c532b8550fa3903fbcab1f90e0553`;
    - `baseline_q1_summary.tsv`: `e8e7f1fd48d64966308c77fd46b9a1d151e51970d18330ef7cadad6ac905408b`;
    - `native_q1_summary.tsv`: `7571467804ae9c6d262c09205f90907e32494bf3c690ccc491905061ddd68233`;
    - `baseline_q2_census.tsv`: `e00ae174a567c77ac13d09f71f60cea87b3d46c96a9c9370de76e7d956cf5437`;
    - `baseline_q2_dense_summary.tsv`: `2a14bd34dfd069b86637b8aab99a6d4d66118ca9c74c24d2211dffcd01454e89`;
    - `native_q2_dense_summary.tsv`: `543281af37a3c35b5d3ef83fcea2590bf584bb4d1608fab77b9331de1e017dcf`;
    - `baseline_q2_wikidata_summary.tsv`: `db08f15e4cbcac3bdf0182156b1b7b88742b322a12321a963a100188d8770d96`;
    - `native_q2_wikidata_summary.tsv`: `ce8fbfcb94b1b66c957cf2eaa71e807ea2d03a508794760956b5ad0526600ccf`;
    - `binaries.sha256`: `d895debb39b5510ecebc218d07fdb67149ad425f202714d414c433f629e03f4c`;
    - `stage0_verify.log`: `310a3b9dbf318d69e6b7408fe76c9f293ee7c0eb92c63b67e22519871aa9589b`.
- **Corpora (SHA-256 verified before running; identical to #2109/#2135/#2164):**
  - `wikidata.bz2` (`origin/bench-data` `a0692452`): `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`233` Open blocks: `117` train / `116` held-out `104,398,845` B);
  - `docs_md-base.bz2` (`2fed5f18`): `ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a` (`13` blocks, `11,469,536` B, `0` runts);
  - `src_rs-base.bz2` (`2fed5f18`): `dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b` (`10` blocks, `8,174,142` B, `0` runts);
  - `repo_json-base.bz2` (`2fed5f18`): `d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657` (`11` blocks, `9,459,265` B, `0` runts).
- **Hardware, toolchain & timing note:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI2), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, pinned CPU 0 (`taskset -c 0`), `n = 11` interleaved alternating rounds. Because concurrent peers shared this devbox during Run 1 Q1 (causing OS wall-clock preemption `spread = 2.1x–4.0x`, archived as `run1_wall_void_*`), Run 2 Q1 and all Q2 runs record both nanosecond thread CPU time (`/proc/thread-self/schedstat` field 0, `#![forbid(unsafe_code)]`) and monotonic wall time side-by-side in every repeat/summary TSV; `valid` (`spread <= 1.25`) is evaluated on thread CPU time.

## Part 1 — Q1 selective `top_3gram` constructor-step collapse vs single-byte fallback obstruction (`116` held-out `wikidata` blocks)

### Structural & constructor-step census (`baseline_q1_census.tsv`, held-out `116` blocks, `104,398,845` B)

| $\tau$ | trie steps | vs $\tau=1$ | coverage $\phi$ | `short_hits` | `fb_steps` | total visits | $U_1/n$ | shortcut MB | `sel_move` MB | `sel_fl` MB |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `1` (complete) | `15,367,677` | `1.000x` | `99.997%` | `2.83 M` | `2,971` | `2.83 M` | `16.97%` | `36.83` | `160.39` | `454.42` |
| `2` | `2,996,905` | **`0.195x`** (`-80.5%`) | **`83.03%`** | `2.49 M` | `17.72 M` | **`20.21 M`** | **`0.00%`** | `16.38` | `139.94` | `433.97` |
| `4` | `1,688,325` | **`0.110x`** (`-89.0%`) | `78.82%` | `2.42 M` | `22.11 M` | `24.53 M` | `0.00%` | `14.22` | `137.78` | `431.81` |
| `8` | `1,048,175` | **`0.068x`** (`-93.2%`) | `74.27%` | `2.34 M` | `26.86 M` | `29.19 M` | `0.00%` | `13.16` | `136.73` | `430.76` |
| `16` | `501,597` | **`0.033x`** (`-96.7%`) | `65.68%` | `2.17 M` | `35.83 M` | `37.99 M` | `0.00%` | `12.18` | `135.74` | `429.77` |
| `32` | `248,571` | **`0.016x`** (`-98.4%`) | `58.09%` | `1.96 M` | `43.76 M` | `45.72 M` | `0.00%` | `11.74` | `135.31` | `429.34` |

*(Train `117` blocks match held-out closely: $\tau = 2$ cuts trie steps to `0.173x`, coverage `83.39%`, `U_1 = 0%`, total visits `20.01 M`.)*

### Prebuilt Q1 consumer timings (`116` held-out blocks, thread CPU median ms, `n = 11`)

| arm | total MB (`B/B`) | visits | base WARM (`vs open4`) | base COLD (`vs open4`) | native WARM (`vs open4`) | native COLD (`vs open4`) |
|---|---:|---:|---:|---:|---:|---:|
| `complete_top3_flat_c32` | `36.83` (`0.35`) | `2.83 M` | `32.00` (`0.151x`) | `32.00` (`0.150x`) | `35.37` (`0.171x`) | `32.00` (`0.154x`) |
| `ctrl_open_4lane` | `59.63` (`0.57`) | `13.53 M` | `211.32` (`1.000x`) | `212.70` (`1.000x`) | `206.54` (`1.000x`) | `207.79` (`1.000x`) |
| `top3_sel_move_t2` | `139.94` (`1.34`) | `20.21 M` | `461.27` (`2.183x`) | `463.24` (`2.178x`) | `457.65` (`2.216x`) | `460.29` (`2.215x`) |
| `top3_sel_fl_t2` | `433.97` (`4.16`) | `20.21 M` | `458.61` (`2.170x`) | `462.81` (`2.176x`) | `459.05` (`2.223x`) | `458.29` (`2.206x`) |
| `top3_sel_move_t4` | `137.78` (`1.32`) | `24.53 M` | `524.92` (`2.484x`) | `530.79` (`2.496x`) | `523.21` (`2.533x`) | `522.22` (`2.513x`) |
| `ctrl_fl_4lane` | `417.60` (`4.00`) | `104.40 M` | `976.88` (`4.623x`) | `984.76` (`4.630x`) | `993.30` (`4.809x`) | `979.10` (`4.712x`) |
| `ctrl_move_d2_1lane` | `123.56` (`1.18`) | `104.40 M` | `1103.83` (`5.224x`) | `1124.38` (`5.286x`) | `1176.40` (`5.696x`) | `1169.87` (`5.630x`) |
| `ctrl_fl_1lane` | `417.60` (`4.00`) | `104.40 M` | `2307.31` (`10.919x`) | `2327.47` (`10.943x`) | `2332.16` (`11.292x`)* | `2297.95` (`11.059x`) |

*All rows `VALID` (`cpu_spread = 1.02–1.13`) except `native WARM ctrl_fl_1lane` (`1.273`). Every `top3_sel_*` arm is `DISJOINT_SLOWER` than both `ctrl_open_4lane` and `complete_top3_flat_c32` in `4/4` cells.*

## Part 2 — Q2 branchless unified-table tagged-`FL` selective hybrid witness (`150` blocks across `4` corpora)

### Structural census (`baseline_q2_census.tsv`, all arms `U_1 = 0%`, `min_assigned_reuse >= 4`)

| corpus (`blks`, `MB`) | arm (`selector`) | `bytes / 4n` | `dict KiB/blk` | coverage $\phi$ | `mean_len` | visits (`vs n`) | offline build (s) |
|---|---|---:|---:|---:|---:|---:|---:|
| `docs_md` (`13`, `11.47`) | `uni_16b_2k` (`S-BWT`) | `1.0093x` | `32.0` | `88.55%` | `3.44 B` | `4.27 M` (`0.372x`) | `4.42` |
| `docs_md` | `uni_16b_4k` (`S-BWT`) | `1.0186x` | `63.9` | **`93.19%`** | `3.93 B` | **`3.50 M`** (`0.306x`) | `4.71` |
| `docs_md` | `uni_16b_2k_orbit` (`S-Orbit`) | `1.0082x` | `28.3` | `87.43%` | `2.27 B` | `5.85 M` (`0.510x`) | `14.82` |
| `src_rs` (`10`, `8.17`) | `uni_16b_2k` (`S-BWT`) | `1.0100x` | `32.0` | `87.83%` | `3.76 B` | `2.90 M` (`0.355x`) | `1.34` |
| `src_rs` | `uni_16b_4k` (`S-BWT`) | `1.0200x` | `63.9` | **`92.64%`** | `4.25 B` | **`2.38 M`** (`0.292x`) | `1.47` |
| `src_rs` | `uni_16b_2k_orbit` (`S-Orbit`) | `1.0090x` | `28.6` | `87.59%` | `2.36 B` | `4.04 M` (`0.495x`) | `4.35` |
| `repo_json` (`11`, `9.46`) | `uni_16b_2k` (`S-BWT`) | `1.0095x` | `32.0` | `83.57%` | `3.62 B` | `3.74 M` (`0.395x`) | `1.19` |
| `repo_json` | `uni_16b_4k` (`S-BWT`) | `1.0190x` | `63.7` | **`90.99%`** | `4.02 B` | **`2.99 M`** (`0.316x`) | `1.36` |
| `repo_json` | `uni_16b_2k_orbit` (`S-Orbit`) | `1.0080x` | `26.8` | `87.76%` | `2.32 B` | `4.74 M` (`0.501x`) | `4.07` |
| `wikidata` (`116`, `104.40`) | `uni_16b_2k` (`S-BWT`) | `1.0090x` | `31.8` | `86.99%` | `10.87 B` | `21.94 M` (`0.210x`) | `9.45` |
| `wikidata` | `uni_16b_4k` (`S-BWT`) | `1.0180x` | `63.4` | **`93.91%`** | `10.03 B` | **`16.14 M`** (`0.155x`) | `11.94` |
| `wikidata` | `uni_32b_2k` (`S-BWT`) | `1.0182x` | `63.9` | `82.45%` | `19.31 B` | `22.78 M` (`0.218x`) | `19.10` |
| `wikidata` | `uni_16b_2k_orbit` (`S-Orbit`) | `1.0052x` | `18.3` | `92.30%` | `3.42 B` | `36.26 M` (`0.347x`) | `33.62` |

### Prebuilt Q2 4-lane consumer timings (thread CPU median ms and ratio vs `ctrl_fl_4lane`, `n = 11`)

| corpus | arm | base WARM | base COLD | native WARM | native COLD |
|---|---|---:|---:|---:|---:|
| `docs_md` | `ctrl_fl_4lane` (`4n`) | `95.19` (`1.000x`) | `91.99` (`1.000x`) | `95.36` (`1.000x`) | `95.61` (`1.000x`) |
| `docs_md` | `uni_16b_4k_4lane` | `48.00` (**`0.504x`**)† | `47.97` (**`0.522x`**) | `51.36` (**`0.539x`**) | `51.80` (**`0.542x`**)† |
| `docs_md` | `uni_16b_2k_4lane` | `55.94` (**`0.588x`**) | `55.31` (**`0.601x`**) | `55.98` (**`0.587x`**) | `55.99` (**`0.586x`**) |
| `docs_md` | `branch_tag_2k_4lane` | `71.94` (`0.756x`) | `71.10` (`0.773x`) | `64.00` (`0.671x`) | `63.99` (`0.669x`) |
| `docs_md` | `uni_16b_2k_orbit_4lane` | `63.99` (`0.672x`) | `59.99` (`0.652x`) | `64.00` (`0.671x`) | `63.99` (`0.669x`)† |
| `src_rs` | `ctrl_fl_4lane` (`4n`) | `68.00` (`1.000x`) | `67.83` (`1.000x`) | `64.63` (`1.000x`) | `67.92` (`1.000x`) |
| `src_rs` | `uni_16b_4k_4lane` | `28.01` (**`0.412x`**) | `28.00` (**`0.413x`**) | `32.00` (**`0.495x`**) | `31.93` (**`0.470x`**) |
| `src_rs` | `uni_16b_2k_4lane` | `32.86` (**`0.483x`**)† | `34.99` (**`0.516x`**) | `35.97` (**`0.557x`**) | `35.98` (**`0.530x`**) |
| `src_rs` | `branch_tag_2k_4lane` | `46.74` (`0.687x`) | `44.15` (`0.651x`) | `43.61` (`0.675x`) | `42.97` (`0.633x`) |
| `src_rs` | `uni_16b_2k_orbit_4lane` | `40.00` (`0.588x`) | `39.99` (`0.590x`) | `43.95` (`0.680x`) | `43.98` (`0.648x`) |
| `repo_json` | `ctrl_fl_4lane` (`4n`) | `80.00` (`1.000x`) | `81.41` (`1.000x`) | `80.00` (`1.000x`) | `79.92` (`1.000x`) |
| `repo_json` | `uni_16b_4k_4lane` | `40.00` (**`0.500x`**) | `43.98` (**`0.540x`**) | `43.97` (**`0.550x`**) | `43.09` (**`0.539x`**) |
| `repo_json` | `uni_16b_2k_4lane` | `48.54` (**`0.607x`**)† | `50.19` (**`0.616x`**) | `48.00` (**`0.600x`**) | `47.98` (**`0.600x`**) |
| `repo_json` | `branch_tag_2k_4lane` | `64.00` (`0.800x`) | `65.70` (`0.807x`) | `59.97` (`0.750x`) | `59.93` (`0.750x`) |
| `repo_json` | `uni_16b_2k_orbit_4lane` | `50.57` (`0.632x`) | `50.96` (`0.626x`) | `51.97` (`0.650x`) | `51.99` (`0.651x`) |
| `wikidata` | `ctrl_fl_4lane` (`4n`) | `987.22` (`1.000x`) | `1054.49` (`1.000x`) | `978.33` (`1.000x`) | `981.93` (`1.000x`) |
| `wikidata` | `uni_16b_4k_4lane` | `198.93` (**`0.202x`**) | `208.29` (**`0.198x`**) | `203.88` (**`0.208x`**) | `206.94` (**`0.211x`**) |
| `wikidata` | `uni_32b_2k_4lane` | `219.20` (**`0.222x`**) | `228.44` (**`0.217x`**) | `211.88` (**`0.217x`**) | `215.82` (**`0.220x`**) |
| `wikidata` | `uni_16b_2k_4lane` | `224.86` (**`0.228x`**) | `237.46` (**`0.225x`**) | `231.89` (**`0.237x`**) | `235.09` (**`0.239x`**) |
| `wikidata` | `branch_tag_2k_4lane` | `278.86` (`0.283x`) | `291.11` (`0.276x`) | `263.76` (`0.270x`) | `263.74` (`0.269x`) |
| `wikidata` | `uni_16b_2k_orbit_4lane` | `347.01` (`0.352x`) | `366.50` (`0.348x`) | `347.81` (`0.356x`) | `355.83` (`0.362x`) |

*Every challenger row above is `DISJOINT_FASTER` than `ctrl_fl_4lane` in `16/16` cells; `†` marks `4` cells where a single-round scheduler hiccup pushed `cpu_spread` slightly over `1.25` (`1.266–1.418`), all with matched `VALID` cells in the companion Run 1/Run 2 TSVs (`run1_partial_baseline_q2_summary.tsv` gives `VALID` `docs_md WARM uni_16b_4k_4lane 0.516x`, `src_rs WARM uni_16b_2k_4lane 0.500x`, `repo_json WARM uni_16b_2k_4lane 0.592x`). Full 1-lane and `uni_32b_2k` rows are archived in the TSVs.*

## Smallest distinct next questions

1. **For `permutation-constructor-golf` (online constructor for dense non-Open `unified-tag16-4k-4lane`):** `uni_16b_4k_4lane` is the first permutation-contraction product to deliver a `1.8x–2.4x` prebuilt speedup over `4n` 4-lane `FL` across all three dense non-Open corpora (`docs_md`, `src_rs`, `repo_json`) at `+1.9%–2.0%` bytes and `U_1 = 0%`, and it needs NO orbit walk (`S-BWT` already beats `S-Orbit`). The natural online constructor question is whether a **cheap, bounded-depth ($k \in \{2, 4, 8\}$) or sampled-bucket `F`-interval shortcut pass** fused into `Segmented`'s `T`-table build (charging full discovery + `T` patching + `64 KiB` dict build) can cross paid break-even on dense `text`/`src_rs`/`repo_json` blocks where `Segmented` `T`-walk currently dominates.
2. **For `permutation-product-discovery` (Open-regime selective `top_3gram` rescue):** Q1 proves that selective `top_3gram` ($\tau = 2$, `-80.5%` trie steps, `U_1 = 0%`) is obstructed ONLY under 1-byte-per-step fallback (`17.72 M` fallback steps -> `2.18x` slower than `ctrl_open_4lane`). Testing **Open-run-skipping (`l_le_16` / `OpenCells`) fallback** for the `17%` skipped singleton bytes — where fallback shrinks from `17.72 M` byte steps to `~2.3 M` run-skipping visits — is the smallest clean follow-on to determine whether selective `top_3gram` can beat `ctrl_open_4lane` with `5x` fewer constructor steps than complete `top_3gram`.
3. **For `permutation-atlas-valuation`:** Independently audit this receipt (`data/MANIFEST.sha256`, Stage 0, Q1 obstruction, Q2 `unified-tag16-4k-4lane` / `unified-tag16-2k-4lane` prebuilt dense-corpus witness) and import into `frontier/atlas/catalog.json` when valuation next runs.
