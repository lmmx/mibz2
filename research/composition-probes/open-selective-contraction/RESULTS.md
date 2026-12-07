# Results: Open-Run-Skipping Selective Partial Contraction (`decoder-composition--open-selective-contraction`)

- **Investigation:** `decoder-composition--open-selective-contraction` (`mechanism: open-run-skipping-selective-contraction`)
- **Pre-data protocol freeze:** commit `5f1b04339ced159ee1bc4f19c5cc1b4416c527cc`, [`PROTOCOL.md`](PROTOCOL.md) (SHA-256 `99f1aff6b36fea20a76721c3cd62ea81c7fb49879910e77bf09587ab3ae63ac1`)
- **Frozen Stage 3 implementation:** commit `834af294dc47640028ca1ea1826b529b06d5c62a` (`#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` PASS; zero edits to `src/`, root `Cargo.toml`, `frontier/atlas/catalog.json`, or `bench/workstation-queue.txt`)
- **Frozen binaries (`data/binaries.sha256`):**
  - `baseline`: `ee65f8617a5cbf6fd1e208788f2237ed5a33fb57ab1a3664f761b82b099d70d2`
  - `native` (`-C target-cpu=native`): `e7db1cb24cf68f5830cbc7f58bc1f635c783615e25a402f169b3811967d748bf`
  - `jcc32` (`-x86-align-branch-boundary=32` + `fused+jcc+jmp`): `1838c7a2688cc8071410714cfde52aabaeb9827ab5c342d0a0c544a3c17fa405`
- **Corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; `431` blocks, `233` admitted Open: `117` train / `116` held-out `104,398,845` B) + deterministic `guard_runs`, `guard_text`, `guard_random` (`24` blocks).
- **Hardware & timing:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI2), `rustc 1.100.0 (0ef1bc386 2026-11-09)`, pinned CPU 0 (`taskset -c 0`), `n = 7` interleaved rotating repeats, nanosecond thread CPU time (`/proc/thread-self/schedstat` field 0) + wall time side-by-side (`VALID` iff control thread-CPU `max/min <= 1.25`). Raw archive: [`data/MANIFEST.sha256`](data/MANIFEST.sha256) (16 files, including retained `q1_base_warm_run1_void.txt`).
- **Effort consumed:** ~1.1 h of 1.5 h budget.

## 1. Strict C2 Dispositions

- **Rule 0 (Exactness & Error Parity — Theorems 1 & 1B): PASS (100% on both frozen binaries).**
  - Finite exhaustive & seeded checks: `1,022` binary BWTs (`9,198` checks), `1,092` ternary BWTs (`6,552` checks), `510` arbitrary multi-cycle/periodic binary columns (`7,172` checks), `360` seeded large multi-cycle/periodic columns (`n = 256..1024`), `4/4` invalid rejections, `4/4` corrupt-stream parity checks (`NotBz2`, `RunUnfinished`, CRC mismatch, truncated).
  - Real corpora & guards: `431/431` Wikidata blocks × 3 $\tau \in \{2, 4, 8\}$ × (`1L` + `4L` + `unrle` + `crc32`) = `1,293` checks (`0` failures, `U_1 == 0`, `0` code-cap overflows); `24/24` guard blocks exact (`0` failures).
- **Rule 1 (Q1 Prebuilt Open-Run-Skipping Fallback Rescue, `E <= 0.70x ctrl_open_4lane`): DECISIVE FAIL / SCOPED OBSTRUCTION (5/5 `VALID` cells).**
  - Replacing `#2257` Q1's 1-byte `MoveD2Fl`/`DenseFl` fallback (`2.18x–2.22x` slower than `ctrl_open_4lane`) with zero-branch 4-lane `OpenCells` run-skipping fallback (`V = Ret_A`) improves `top3_sel` from `2.18x` to **`1.31x–1.44x`**, and removing `LONG`-branch misprediction via `Flat32Dict` improves it further to **`1.21x–1.35x`**, **yet every selective hybrid arm remains slower than `ctrl_open_4lane` in 5/5 `VALID` cells** (`DISJOINT_SLOWER` in 4/4 inline16 cells + JCC-32B, and `DISJOINT_SLOWER` in 4/5 `Flat32Dict` cells).
- **Rule 2 (Q2 Paid End-to-End `C + E + R` vs `mibz2::open::OpenCells + RLE1 + CRC`, `<= 0.95x`): DECISIVE FAIL / SCOPED OBSTRUCTION (5/5 `VALID` held-out cells).**
  - Despite our run-native affine-interval $\tau$-pruned backward trie achieving **`92.9%–94.4%` O(1) single-run zero-copy fast path** (`trie_ms = 52–203 ms` CPU vs `#2257`'s `9,450 ms` offline builder, zero `4n` `LF` array, `U_1 = 0%`), paid `C + E + R` runs **`2.02x–2.28x`** of `prod_mibz2_open` (`1.82x–2.23x` of matched `open_core_L16`, `DISJOINT_SLOWER` in 5/5 `VALID` cells) and uses `+13.5%–+21.0%` persistent memory (`69.8–74.5` vs `61.5 MB`) plus `1.8–2.6 MiB/blk` construction scratch.
  - Guards: `24/24` exact PASS (`U_1 == 0`, eliminating complete `top_3gram`'s `80.99%` `guard_text` bloat); sub-12 ms guard timing cells are `VOID` (`UNRESOLVED`) due to Linux's `4 ms` `schedstat` tick quantum.

## 2. Primary Scientific Finding: Reuse-Concentration Anti-Synergy (Exact Zero-Split Visit Floor)

`#2257` conjectured that replacing 1-byte fallback on the `16.97%` skipped singleton bytes (`17.72 MB` at $\tau = 2$) with `OpenCells` (`L = 16`) run-skipping fallback would compress `17.72 M` fallback steps into `~2.3 M` visits (assuming the block-wide mean `7.7 B/visit`). **Our exact orbit-arc partition on held-out `wikidata[117..233]` (`data/anatomy_heldout.txt`) refutes that estimate by `3.7x`:**

| $\tau$ | `openL16` visits | `Ret_A` `m` | actual `Ret_A` visits | `short_hits` | `open` visits in $S_\tau$ (`B/vis`) | `open` visits in skip (`B/vis`) | **zero-split floor** (`vs openL16`) | `skip` MB | `LONG%` | `persist` MB | `u1_B` |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `2` | `13.53 M` | `16.22 M` | `11.20 M` | `2.49 M` | `5.04 M` (`17.20`) | **`8.49 M` (`2.09`)** | **`10.98 M` (`0.812x`)** | `17.72` | `21.3%` | `74.47` | `0` |
| `4` | `13.53 M` | `16.22 M` | `12.29 M` | `2.42 M` | `3.95 M` (`20.84`) | **`9.58 M` (`2.31`)** | **`12.00 M` (`0.887x`)** | `22.11` | `19.4%` | `72.07` | `0` |
| `8` | `13.53 M` | `16.22 M` | `13.38 M` | `2.34 M` | `2.84 M` (`27.26`) | **`10.68 M` (`2.51`)** | **`13.02 M` (`0.962x`)** | `26.86` | `17.8%` | `70.91` | `0` |
| `16` | `13.53 M` | `16.22 M` | `15.40 M` | `2.17 M` | **`0.82 M` (`83.98`)** | `12.71 M` (`2.82`) | **`14.87 M` (`1.100x`)** | `35.83` | `15.4%` | `69.82` | `0` |
| `32` | `13.53 M` | `16.22 M` | `15.68 M` | `1.96 M` | **`0.54 M` (`113.17`)** | `12.99 M` (`3.37`) | **`14.95 M` (`1.105x`)** | `43.76` | `15.1%` | `69.34` | `0` |

*(Train `wikidata[0..117]` reproduces the identical law: at $\tau = 2$, `open_in_skip = 8.55 M` at `2.05 B/visit`, `65.6%` of `openL16`'s `13.04 M`, zero-split floor `11.06 M = 0.848x`; at $\tau = 16$, `open_in_S = 0.79 M` at `92.37 B/visit`.)*

**Three locked causal mechanisms explain both Q1 and Q2:**
1. **Reuse-Concentration Anti-Synergy (structural lower bound):** `62.7%` (`8.49 M / 13.53 M` held-out; `65.6%` train) of `OpenCells`'s retained-row visits live inside the `17.0%` unique (`U_1`, `reuse == 1`) bytes at **`2.09 B/visit`**, because unique entity IDs and rare literals form thin (`width <= 16`) $L$-runs. Meanwhile, on the reused substrings ($\tau \ge 2$), thick $L$-runs (`width > 16`) already collapse them inside `OpenCells` to `17.20 B/visit` ($\tau = 2$), `83.98 B/visit` ($\tau = 16$, `0.82 M` Open visits vs `2.17 M` `top_3gram` hits!), and `113.17 B/visit` ($\tau = 32$). Therefore, **any** reuse-gated (`U_1 = 0%`) `top_3gram` contraction paired with `OpenCells` fallback cannot break below **`0.812x` visits** even with zero splitting. Complete `top_3gram` (`\tau = 1`) only reached `2.83 M` visits by paying online construction cost to expand `17.72 MB` of one-use `U_1` bytes.
2. **`LONG` Indirection & Footprint Penalty:** `ctrl_open_4lane` serves `93.6%` of its `13.53 M` visits directly from `inline16[c]` (`6.4%` `LONG`). `hyb_open_t2` triples `LONG` steps to `21.3%` (`2.38 M`), adding branch mispredictions and `spelling` misses (`1.31x–1.44x`). Switching to branchless `Flat32Dict` cuts `hyb_open_t2` by `-7..10%` (`1.21x–1.35x`), but adds a `spans -> spelling` indirection on the `8.49 M` short fallback steps (`ctrl_open_flat32` slows to `1.18x–1.25x`), erasing the remaining `-17%` visit reduction.
3. **Paid Construction Gap:** On `wikidata[0..117]` train CPU breakdown (`prod = 296.5 ms`), `hyb_open_t4..t16` pays `disc` (`113–131 ms`) + `openC` (`163–193 ms`) + `trie` (`52–119 ms`) + `E4` (`223–267 ms`) + `R` (`24–63 ms`) = `657–730 ms` (`2.21x–2.46x` prod). Even if `E4` converted the `0.812x` zero-split floor linearly (`~30 ms` ceiling), discovery + trie construction exceeds the oracle emission saving by `~6x–10x`.

## 3. Stage 3 Held-Out Q1 & Q2 Tables (`wikidata[117..233]`, `116` blocks, `n = 7`)

### Q1 Prebuilt 4-Lane Consumer (Thread CPU Median ms, 5/5 `VALID`)

| Cell (`ctrl` spread) | `ctrl_open_4lane` | `hyb_t2` | `hyb_t4` | `hyb_t8` | `hyb_t16` | `ctrl_flat32` | `hyb_t2_flat32` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `base WARM` (`1.1916` VALID) | `175.36` | `230.39` (`1.314x` DS) | `247.08` (`1.409x` DS) | `257.75` (`1.470x` DS) | `278.23` (`1.587x` DS) | `206.20` (`1.176x` OV) | `214.55` (`1.224x` OV) |
| `base EVICT64` (`1.1127` VALID) | `171.03` | `230.41` (`1.347x` DS) | `247.01` (`1.444x` DS) | `251.14` (`1.468x` DS) | `279.55` (`1.635x` DS) | `203.55` (`1.190x` DS) | `206.69` (`1.209x` DS) |
| `native WARM` (`1.1184` VALID) | `180.18` | `238.07` (`1.321x` DS) | `244.93` (`1.359x` DS) | `258.62` (`1.435x` DS) | `282.63` (`1.569x` DS) | `221.95` (`1.232x` DS) | `230.78` (`1.281x` DS) |
| `native EVICT64` (`1.1670` VALID) | `173.67` | `235.24` (`1.355x` DS) | `250.02` (`1.440x` DS) | `265.14` (`1.527x` DS) | `285.36` (`1.643x` DS) | `216.88` (`1.249x` DS) | `233.83` (`1.346x` DS) |
| `jcc32 WARM` (`1.1568` VALID) | `159.98` | `230.31` (`1.440x` DS) | `245.02` (`1.532x` DS) | `251.26` (`1.571x` DS) | `274.94` (`1.719x` DS) | `199.19` (`1.245x` DS) | `207.72` (`1.298x` DS) |

*(DS = `DISJOINT_SLOWER`, OV = `OVERLAP`. `base WARM` Run 1 `spread = 1.3557` VOID retained as `data/q1_base_warm_run1_void.txt`.)*

### Q2 Full Paid End-to-End `C + E + RLE1 + CRC` (Thread CPU Median ms, 5/5 `VALID`)

| Cell (`prod` spread) | `prod_mibz2_open` | `open_core_L16` | `hyb_open_t4` | `hyb_open_t8` | `hyb_open_t16` |
|---|---:|---:|---:|---:|---:|
| `base WARM` (`1.0349` VALID) | `303.22` | `337.02` (`1.111x`) | `684.32` (`2.257x` DS) | `646.61` (`2.132x` DS) | `618.24` (`2.039x` DS) |
| `base EVICT64` (`1.1280` VALID) | `301.05` | `337.36` (`1.121x`) | `685.84` (`2.278x` DS) | `645.43` (`2.144x` DS) | `615.64` (`2.045x` DS) |
| `native WARM` (`1.1006` VALID) | `312.79` | `338.92` (`1.084x`) | `686.35` (`2.194x` DS) | `654.07` (`2.091x` DS) | `633.25` (`2.025x` DS) |
| `native EVICT64` (`1.0429` VALID) | `302.92` | `335.52` (`1.108x`) | `687.88` (`2.271x` DS) | `651.04` (`2.149x` DS) | `624.43` (`2.061x` DS) |
| `jcc32 WARM` (`1.1161` VALID) | `297.29` | `297.28` (`1.000x`) | `663.67` (`2.232x` DS) | `623.74` (`2.098x` DS) | `605.10` (`2.035x` DS) |

## 4. Reusable Capabilities & Implications for 10 GB/s

1. **Reusable exact artifacts:**
   - Theorem 1/1B zero-branch hybrid `OpenCells` (`V = Ret_A`) + 4-lane `A`-sampled slab emitter (`src/open_core.rs`, `#![forbid(unsafe_code)]`, `24,575+` verified checks).
   - Run-native affine-interval $\tau$-pruned backward trie (`src/run_trie.rs`, zero `4n` `LF` array, `92.9%–94.4%` single-run O(1) fast path, `46x–180x` faster than `#2257`'s offline row-by-row trie).
2. **Architectural redirection for 10 GB/s on Wikidata:**
   - Do **not** spend further effort trying to pair reuse-gated (`U_1 = 0%`) `top_3gram` contraction with `OpenCells` (`L = 16`) fallback: `OpenCells` already achieves `17–113 B/visit` on reused substrings, while `63–66%` of its visits are `2.05–2.09 B/visit` unique `U_1` thin runs that reuse-gated dictionaries cannot contract.
   - To accelerate the `8.49 M` `U_1` thin-run visits on Wikidata without paying to build one-use dictionaries, attack **per-visit cost on the `13.53 M` retained graph itself** (e.g., fusing `OpenCells` 4-lane slab emission with in-slab `RLE1 + CRC` to eliminate `lanes.rs` chunk-permute + tail-shift + cold RLE/CRC pass, shrinking `edges[]` working-set footprint / higher-MLP prefetching on the `82%` 1-byte literal streaks, or cross-stage MTF+A6a+A6c fusion).
