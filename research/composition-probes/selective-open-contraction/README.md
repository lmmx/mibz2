# Selective Partial Contraction with Open Run-Skipping Fallback (`decoder-composition--selective-open-contraction`)

- **Investigation ID:** `decoder-composition--selective-open-contraction`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanism:** `selective-top3gram-open-fallback`
- **Base commit:** `4506ffb56623d8329729e1c764a0b01cf3031473` (`origin/master`)
- **Pre-data frozen registration:** commit `a1bb0d9617c8c1eec1b46f4e2eaabf3a25373829` ([`registration.md`](registration.md), SHA-256 `21545ea2be9a9aa46baa67bc077a7ee36a97dc1b61b0c13a9a6a0e8e04fbd951`)
- **Frozen Stage 3 implementation:** commit `dcf2e1d8e69d37c07dc70049d7957782211630a9` (`#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` 3/3 PASS; zero edits to `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json`)
- **Frozen Stage 3 binaries (`data/binaries.sha256`):**
  - `base`: `a3972425bb024f3aaf754813ef1d09aea17103941e9550df49146f9966a4c010`
  - `jcc32`: `1d9c831b4e01e10bc042df27c849d5a9e7842777aadb17150b2f71e7a9bc515f`
  - `native`: `b2d9641e773dc2c5088c480e787b49a50c68db26d40f0e45e775267fd41bf707`
- **Corpora:**
  - `wikidata.bz2` (`origin/bench-data` `a0692452`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`): `233` Open blocks (`117` train `105,298,817` B / `116` held-out `104,398,845` B)
  - `src_rs.bz2` (SHA-256 `8378880c68e9fe8335db2ef5ba68eb6d8ceb893eaea07066e149f0e55757bdc9`, 2 dense blocks), `docs_md.bz2` (SHA-256 `092e9986705d22e9bb9f5a13f405be40ef739fabce4a03ff54b4202ae4880cad`, 5 dense blocks), plus synthetic `guard_runs` (`8 x 200k`), `guard_random` (`8 x 100k`), `guard_onebyte` (`4 x 200k`).
- **Effort consumed:** ~1.7 of 2.0 active work hours (local 2-vCPU Haswell KVM VM, `rustc 1.100.0`, pinned CPU 0, steal-free `/proc/thread-self/schedstat` thread CPU time + wall time). Local VM diagnostic evidence only; not i9-10900K adoption evidence.

## 1. Frozen Verdicts (Strict C2)

- **Rule 0 (Exactness & Error Parity): PASS (100%).**
  - Exhaustive unit tests (`cargo test --release`): `0` failures across all `642` binary columns ($n = 1..=6$, `41,088` parameter combinations), all `873` permutations ($n = 1..=6$), all `363` ternary columns ($n = 1..=5$), synthetic 4096-byte 4-lane anchored walk, periodic multi-cycle blocks, and malformed `orig_ptr >= n` / empty-block rejection.
  - Real corpus parity on all 3 frozen binaries (`exact_base.txt`, `exact_jcc32.txt`, `exact_native.txt`): **`233/233` Wikidata Open blocks** × `9` arms (`2,097/2,097` BWT + RLE1 + CRC32 checks, `0` mismatches, `233/233` engaged `lanes4`, `0` wide-edge spills, `0` declined), plus all guard blocks and malformed/corrupt-CRC rejection.
- **Rule 1 (Q1 — Prebuilt Open-Fallback Rescue of `#2257` Q1, `<= 0.70x ctrl_openr_l16_4l` + zero overlap): SCOPED OBSTRUCTION (FAIL in 6/6 `VALID` cells).**
  - Shortcut-Overlaid `OpenCells` (`ov_t2_l16_4l`, `U_1 = 0%`, zero fallback branch, 4-lane bounded slab) cuts `#2257` Q1's `2.18x` 1-byte-fallback slowdown roughly in half to **`1.059x–1.102x`** of `ctrl_openr_l16_4l`, yet remains **slower than shipped `OpenCells` in all 6/6 `VALID` `{base, jcc32, native} × {WARM, EVICT64}` held-out cells** (`4/6` zero-overlap slower; `ov_t4`/`ov_t8`/`ov_t16` `1.093x–1.276x` slower; `ov_t2_1l` `1.386x–1.473x` slower).
- **Rule 2 (Q2 — Paid End-to-End Composition, `<= 0.95x ctrl_mibz2_open`): SCOPED OBSTRUCTION (FAIL in 3/3 `VALID` WARM builds; EVICT64 paid not needed after decisive 2.6x–2.9x WARM obstruction; partial timeout archive retained).**
  - Across `base`, `jcc32`, and `native` WARM (`3/3 VALID`, `spread = 1.075–1.105`), best paid selective composition (`v2_t16_l32`) measures **`2.64x–2.75x`** `ctrl_mibz2_open` on `C+E` (`726–735` vs `249–275 ms`) and **`2.47x–2.68x`** on full `C+E+RLE1+CRC32` (`712–762` vs `268–305 ms`). Even pure `disc + tbl + trie` (`241–293 ms` CPU) roughly equals shipped `OpenCells`'s entire `C+E` (`249–275 ms`).
  - Guard panel passes cleanly (`guard_runs` 8/8 declined `1.000x`, `guard_random` 8/8 declined `0.999x–1.008x`, `src_rs` 2/2 declined `0.994x–1.004x`, `docs_md` 5/5 declined `1.010x–1.018x`).

## 2. Core Structural Discovery: The `OpenCells` / `S_tau` Positive-Correlation Obstruction (`U_1` Dilemma)

Prior receipt `2026-12-02-selective-partial-contraction.md` (Q1) estimated that replacing 1-byte fallback with `OpenCells` (`LIMIT = 16`) run-skipping fallback would compress the `16.97%` uncovered bytes (`17.72 MB`) into `~2.3 M` visits (`~4.8 M` total visits vs `13.53 M` for `OpenCells`). **Stage 0 held-out census (`data/census_heldout.txt`, `116` blocks, `104,398,845` B) falsifies that independence estimate by `3.8x`:**

| Arm | `tot_vis` | `short_hit` | `A\S_tau` fb | `R_open\A` fb | Shortcut cov% | `fb B/vis` | `in-S B/vis` (OpenCells) | `open_w + shrt_w` | `rep_MB` | `trie_nodes` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `openr_t0_l4` | `8,487,846` | `0` | `0` | `8,487,846` | `0.00%` | `12.30` | — | `1,607 + 0` | `54.13` | `0` |
| `openr_t0_l8` | `10,210,360` | `0` | `0` | `10,210,360` | `0.00%` | `10.22` | — | `1,188 + 0` | `51.84` | `0` |
| **`openr_t0_l16` (shipped)** | **`13,525,480`** | `0` | `0` | **`13,525,480`** | `0.00%` | **`7.72`** | — | **`847 + 0`** | **`58.68`** | `0` |
| `openr_t0_l32` | `17,272,360` | `0` | `0` | `17,272,360` | `0.00%` | `6.04` | — | `601 + 0` | `70.07` | `0` |
| **`sel_t2_l16`** | **`11,203,889`** | `2,490,926` | `341,007` | **`8,371,956`** | **`83.03%`** | **`2.03`** | **`16.82`** (`8.3x`) | **`917 + 703`** | **`71.02`** | `1,345,541` |
| `sel_t4_l16` | `12,287,965` | `2,419,405` | `412,528` | `9,456,032` | `78.82%` | `2.24` | `20.22` (`9.0x`) | `917 + 434` | `68.74` | `832,569` |
| `sel_t8_l16` | `13,384,256` | `2,336,036` | `495,897` | `10,552,323` | `74.27%` | `2.43` | `26.08` (`10.7x`) | `917 + 294` | `67.62` | `521,449` |
| **`sel_t16_l16`** | **`15,399,919`** | `2,165,386` | `666,547` | **`12,567,986`** | **`65.68%`** | **`2.71`** | **`71.62`** (`26.4x`) | `917 + 159` | `66.58` | `252,179` |
| `sel_t32_l16` | `15,679,931` | `1,959,174` | `872,759` | `12,847,998` | `58.09%` | `3.19` | `89.51` (`28.1x`) | `917 + 78` | `66.13` | `143,491` |

**Why this happens:**
1. **`OpenCells` thick-run elimination ($w > 16$) and frequency-gated shortcuts $S_\tau$ ($w \ge \tau$) are strongly positively correlated.** Inside $S_{16}$ (`65.68%` of bytes), `OpenCells` already compressed the corpus to only `957,494` visits (**`71.62 B/visit`**); inside $S_2$ (`83.03%` of bytes), `OpenCells` already achieved **`16.82 B/visit`**.
2. Conversely, **`61.9%` (`8.37 M` of `13.53 M`) of ALL `OpenCells` thin-row visits live inside the `16.97%` uncovered `U_1` singleton tail** (`2.03 B/visit`, `8.3x` denser in thin rows than $S_2$).
3. Therefore, even at $\tau = 2$, total visits drop by only **`-17.2%`** (`13.53 M -> 11.20 M`), which is outweighed by `+21.0%` representation size (`58.68 -> 71.02 MB`), `+91%` `inline16` word count (`847 -> 1,620` words/block, spilling 32 KiB L1d alongside `16 KiB` slabs), and `2.49 M` `LONG` `spelling` indirections. At $\tau \ge 16$, total visits actually **increase** (`+13.9%`) because `I(top_3gram)` anchor stops exceed bypassed thin rows.
4. This exposes the **fundamental `U_1` dilemma** on Wikidata: pruning `U_1` ($\tau \ge 2$) leaves `62%–93%` of `OpenCells` thin visits intact, while contracting `U_1` ($\tau = 1$, `v4d`) spends `O(|U_1|)` per-singleton construction (`~1,040 ms`) on words used exactly once (`amortization = 1`).

## 3. Stage 3 Held-Out Confirmation (`wikidata[117..233]`, `116` blocks, `n = 7` interleaved)

### 3.1 Stage 1 Prebuilt Consumer (Rule 1 — all 6/6 cells `VALID`, thread CPU median ms)

| Cell (`ctrl` spread) | `ctrl_openr_l16_4l` | `ov_t2_l16_4l` | `ov_t4_l16_4l` | `ov_t8_l16_4l` | `ov_t16_l16_4l` | `ov_t2_l16_1l` |
|---|---:|---:|---:|---:|---:|---:|
| `base WARM` (`1.079` **VALID**) | `159.61` (`1.000x`) | `175.90` (**`1.102x`** ZO) | `183.47` (`1.150x` ZO) | `190.52` (`1.194x` ZO) | `203.61` (`1.276x` ZO) | `233.40` (`1.462x` ZO) |
| `base EVICT64` (`1.133` **VALID**) | `166.47` (`1.000x`) | `176.26` (**`1.059x`**) | `184.72` (`1.110x`) | `193.07` (`1.160x` ZO) | `204.11` (`1.226x` ZO) | `230.70` (`1.386x` ZO) |
| `jcc32 WARM` (`1.071` **VALID**) | `159.09` (`1.000x`) | `168.64` (**`1.060x`** ZO) | `175.27` (`1.102x` ZO) | `183.65` (`1.154x` ZO) | `195.19` (`1.227x` ZO) | `228.07` (`1.434x` ZO) |
| `jcc32 EVICT64` (`1.073` **VALID**) | `163.43` (`1.000x`) | `179.57` (**`1.099x`** ZO) | `178.68` (`1.093x` ZO) | `182.89` (`1.119x` ZO) | `197.71` (`1.210x` ZO) | `232.88` (`1.425x` ZO) |
| `native WARM` (`1.131` **VALID**) | `167.53` (`1.000x`) | `180.70` (**`1.079x`**) | `186.91` (`1.116x` ZO) | `193.42` (`1.155x` ZO) | `206.68` (`1.234x` ZO) | `246.80` (`1.473x` ZO) |
| `native EVICT64` (`1.057` **VALID**)* | `159.53` (`1.000x`) | `171.36` (**`1.074x`** ZO) | `181.25` (`1.136x` ZO) | `187.18` (`1.173x` ZO) | `199.38` (`1.250x` ZO) | `231.28` (`1.450x` ZO) |

*\*`native EVICT64` Run 1 (`1.270`, `VOID`) archived append-only as `prebuilt_native_evict64_run1_void.*`; single permitted retry passed `VALID 1.057`. `ZO` = zero repeat overlap slower than `ctrl_openr_l16_4l`.*

### 3.2 Stage 2/3 Paid Composition (Rule 2 — 3/3 WARM builds `VALID`, thread CPU median ms + steal-free CPU phase ledger)

| Build (`ctrl` sprd) | Arm | `CE_cpu` (`vs_ship`) | `Full_cpu` (`vs_ship`) | `disc` | `p1` | `endpt` | `wire` | `tbl` | `trie` | `emit` | `rle` | `pkKiB` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `base WARM` (`1.075`) | `ctrl_mibz2_open` | `268.30` (`1.000x`) | `284.07` (`1.000x`) | — | — | — | — | — | — | `254.8` | `32.0` | — |
| `base WARM` | `ctrl_openr_l16` | `439.65` (`1.639x`) | `470.03` (`1.655x`) | `24.0` | `64.0` | `82.0` | `142.3` | `0.0` | `0.0` | `163.3` | `12.0` | `2552` |
| `base WARM` | `v1_t8_l16` | `788.11` (`2.937x`) | `819.33` (`2.884x`) | `88.0` | `96.1` | `64.5` | `120.3` | `67.8` | `184.7` | `190.0` | `23.7` | `5066` |
| `base WARM` | `v2_t8_l16` | `767.00` (`2.859x`) | `802.45` (`2.825x`) | `87.4` | `60.0` | `87.8` | `115.8` | `91.8` | `147.8` | `222.6` | `8.0` | `5066` |
| `base WARM` | `v2_t16_l32` | `734.86` (`2.739x`) | `761.63` (`2.681x`) | `86.2` | `83.3` | `47.9` | `132.7` | `70.8` | `136.2` | `222.1` | `31.9` | `5292` |
| `base WARM` | `v3_openr_l32` | `454.10` (`1.693x`) | `472.84` (`1.665x`) | `24.0` | `105.2` | `55.5` | `134.6` | `0.0` | `0.0` | `156.8` | `20.0` | `2739` |
| `base WARM` | `v3_openr_l8` | `464.80` (`1.732x`) | `484.40` (`1.705x`) | `24.0` | `96.6` | `180.7` | `143.7` | `0.0` | `0.0` | `94.8` | `28.3` | `2977` |
| `jcc32 WARM` (`1.105`) | `ctrl_mibz2_open` | `249.49` (`1.000x`) | `267.74` (`1.000x`) | — | — | — | — | — | — | `243.1` | `38.8` | — |
| `jcc32 WARM` | `ctrl_openr_l16` | `395.35` (`1.585x`) | `424.85` (`1.587x`) | `19.9` | `43.3` | `55.5` | `176.3` | `0.0` | `0.0` | `144.2` | `11.9` | `2552` |
| `jcc32 WARM` | `v1_t8_l16` | `724.57` (`2.904x`) | `753.81` (`2.816x`) | `79.6` | `75.2` | `63.6` | `95.9` | `91.8` | `169.4` | `192.2` | `16.1` | `5066` |
| `jcc32 WARM` | `v2_t8_l16` | `696.27` (`2.791x`) | `732.80` (`2.737x`) | `83.5` | `63.1` | `60.0` | `108.2` | `83.3` | `124.9` | `184.0` | `27.4` | `5066` |
| `jcc32 WARM` | `v2_t16_l32` | `686.70` (`2.752x`) | `711.85` (`2.659x`) | `82.2` | `60.8` | `47.9` | `104.6` | `96.1` | `72.8` | `225.7` | `24.2` | `5292` |
| `jcc32 WARM` | `v3_openr_l32` | `399.86` (`1.603x`) | `429.99` (`1.606x`) | `27.6` | `61.6` | `36.0` | `147.6` | `0.0` | `0.0` | `155.6` | `20.0` | `2739` |
| `jcc32 WARM` | `v3_openr_l8` | `416.89` (`1.671x`) | `442.75` (`1.654x`) | `36.0` | `83.9` | `127.2` | `95.8` | `0.0` | `0.0` | `87.0` | `20.0` | `2977` |
| `native WARM` (`1.104`) | `ctrl_mibz2_open` | `274.71` (`1.000x`) | `305.43` (`1.000x`) | — | — | — | — | — | — | `287.0` | `24.0` | — |
| `native WARM` | `ctrl_openr_l16` | `446.51` (`1.625x`) | `468.44` (`1.534x`) | `31.9` | `67.8` | `55.6` | `155.0` | `0.0` | `0.0` | `127.9` | `24.0` | `2552` |
| `native WARM` | `v1_t8_l16` | `781.54` (`2.845x`) | `825.15` (`2.702x`) | `87.8` | `39.8` | `63.5` | `155.0` | `80.2` | `186.7` | `187.5` | `43.4` | `5066` |
| `native WARM` | `v2_t8_l16` | `769.65` (`2.802x`) | `777.30` (`2.545x`) | `76.0` | `75.2` | `67.9` | `132.7` | `86.2` | `170.4` | `151.5` | `35.9` | `5066` |
| `native WARM` | `v2_t16_l32` | `726.23` (`2.644x`) | `753.69` (`2.468x`) | `72.0` | `63.7` | `55.2` | `121.9` | `111.8` | `81.9` | `199.8` | `32.0` | `5292` |
| `native WARM` | `v3_openr_l32` | `455.40` (`1.658x`) | `501.80` (`1.643x`) | `24.0` | `55.5` | `42.1` | `146.3` | `0.0` | `0.0` | `172.4` | `32.0` | `2739` |
| `native WARM` | `v3_openr_l8` | `465.11` (`1.693x`) | `493.36` (`1.615x`) | `31.0` | `66.4` | `135.4` | `152.9` | `0.0` | `0.0` | `108.0` | `10.0` | `2977` |

## 4. Implications & Next Eligible Directions

1. **Close the `#2257` Q1 Open-fallback rescue path on Wikidata:** Frequency-gated `top_3gram` shortcuts ($\tau \ge 2$, `U_1 = 0%`) over an `OpenCells` run-skipping fallback cannot beat `OpenCells` even prebuilt (`1.059x–1.276x` slower across 6/6 `VALID` cells) because `61.9%–92.9%` of `OpenCells`'s thin rows sit inside the uncovered `U_1` tail (`2.03–2.71 B/visit`).
2. **Where Wikidata worker speedup actually lives:** Since `OpenCells` (`LIMIT = 16`) already compresses the repetitive `83%` of Wikidata at `16.8–71.6 B/visit` and is already at its local `LIMIT` optimum (`v3_openr_l8` `+5.7%`, `v3_openr_l32` `+1.1%..+3.3%`), future `decoder-composition` challengers targeting the remaining `OpenCells` worker wall should either:
   - Increase MLP or shrink per-step cache cost directly on the `~8.4 M` `U_1` thin-row visits inside `OpenCells` (e.g. `K = 8` lanes or fused `Pass 1` / `mtf-fold` + `A6b` overlay), **or**
   - Pursue the orthogonal **dense non-Open** regime (`docs_md`/`src_rs`/`repo_json`, where `OpenCells` does not apply and `unified-tag16-4k-4lane` showed `1.8x–2.4x` prebuilt speedup over 4-lane `FL`).
