# Overlap-Packed Flat Spelling Arenas (`overlap-packed-spelling`)

- **Investigation:** `decoder-composition--overlap-packed-spelling` (programme `decoder-composition`)
- **Mechanism:** `dag-subspan-and-superstring-spelling-arena`
- **Base commit (`origin/master`):** `458294d5dd2712301973ccf472074c7c0b28c544`
- **Frozen pre-data registration:** `research/composition-probes/overlap-packed-spelling/registration.md` @ `dc02046f07130c5fcee53f7bf068236960537bfb` (SHA-256 `87c488af25f32da2c0759e7959f431e101db061723a53dc805c00a331db20eda`)
- **Stage 0–2 frozen binaries (`62732c18d0e504341340a4c866e9d7c2fb6e5a6e`):**
  - `default`: `55b971b63f1821f58c020431eca44fdde494c2352a0b64c5693a5e3a59bda4a1`
  - `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`): `58ef83af6fa7c2b9d6045fbdf35240e479b74cebcdb1155c1717cfcb4bb47f7e`
- **Canonical corpus:** `target/corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; 431 blocks, 233 Open blocks split strictly into `train = Open[0..117]` and `heldout = Open[117..233]`), plus `ab gen --scale 2` guards (`text`, `runs`, `records`, `random`, `pattern`, `onebyte`).
- **Draws on:** `research/encounters/2026-12-02-pandedup-spectrum-spelling/findings.tsv`, `docs/journal/2026-12-02-pandedup-kmer-spectra-and-flat-spelling.md`, `src/open/endpoint.rs`, `src/open/lanes.rs`.

---

## Executive Verdict (Frozen Decision Rules)

| Frozen Rule | Scope | Outcome | Quantitative Basis (`heldout[117..233]`, 116 Open blocks) |
|---|---|---|---|
| **Rule 0** (Exactness & Safety) | Unit + 233 Wikidata + 6 guards | **PASS** | `#![forbid(unsafe_code)]`, `clippy -D warnings` clean, `3,262` Wikidata Open checks (`233/233` `fast4` on `Open1` and `Open2`) + `102` guard checks + `4/4` unit suites, `0` mismatches (`stage0_verify.txt`). |
| **Rule 1** (Compactness & 256 KiB L2) | `Open2(16, 4)` `P2_super` | **FAIL (split boundary)** | Cuts mean `spelling` **`-32.65%`** (`343.97 -> 231.67 KiB/blk`, passes `>= 25%`), lifting `< 256 KiB` blocks from `2/116 -> 32/116`; however held-out median total (`spelling + desc`) is **`290.9 KiB`** (`> 256 KiB`), vs `248.9 KiB` (`66/117 < 256 KiB`) on `train[0..117]`. (`Open2(16, 8)` `P2_super` achieves `181.5 KiB` median, `113/116 < 256 KiB`.) |
| **Rule 2a** (`Open2` Oracle Rescue) | Prebuilt 4-lane walk | **PASS** | `Open2(16, 4)` `P2_super` hits **`0.7288x`** `[0.6944, 0.7405]` (`def COLD64M`, `9/9`) and **`0.7053x`** `[0.6684, 0.7199]` (`JCC-32B COLD64M`, `9/9`) vs `Open1(16) C0_flat` (`<= 0.90x`, 95% CI well below `0.95`); `P3_hottier` hits **`0.7089x`** / **`0.7086x`** (`9/9`) and beats `Open2(16, 4) C0_flat` at `0.9233x` (`def COLD64M`, `9/9`) and `0.9478x` (`def WARM`, `9/9`). All `60/60` oracle cells `VALID`. |
| **Rule 2b** (`Open1` Oracle Gain) | Prebuilt 4-lane walk | **FAIL** | Despite `-73.76%` `spelling` reduction (`44.20 -> 11.60 KiB/blk`), `Open1(16)` consumer CPU is flat (`P2_super` `0.9800x–1.0152x`, `P3_hottier` `0.9694x–1.0197x`, `A1_freq` `0.9824x–1.0023x`) because `44.2 KiB/blk` is already L2-resident and `99.06%` of `LONG` visits hit the top 256 words. |
| **Rule 3** (Paid Online Composition) | Online `P1_dag` + packing cost wall | **SCOPED OBSTRUCTION (FAIL)** | Online `P1_dag` (`o1_dag`) captures only `-0.76%` of `Open1` spelling bytes (`2,241` hits), regresses paid `C+E` (`1.0055x–1.0226x` across 4/4 `VALID` cells) and increases peak scratch `+9.8%` (`2,587.7 -> 2,841.6 KiB`). Post-construction exact packing costs **`1,395.7–2,382.7 ms`** CPU on `Open2(16, 4)` held-out against only **`5.3–10.0 ms`** oracle consumer saving over `open2_4:c0_flat` (`140x–450x` over break-even budget). |

---

## Five Quantitative Laws Established

1. **Dead unreferenced memoization bytes in shipped `src/open/endpoint.rs:559-564`:** `A1_freq` (which copies only live distinct `LONG` words with zero overlap packing) reduces `Open1(16)` `spelling` by **`-33.3%`** (`5,126.8 -> 3,421.3 KiB`, `44.20 -> 29.49 KiB/blk`) on `heldout[117..233]` and `Open2(16, 4)` by **`-5.3%`** (`39,900.6 -> 37,777.4 KiB`). In `src/open/endpoint.rs:559-564`, `if !memoized { spelling.truncate(start); }` skips truncation whenever a `LONG` rule was memoized before hitting an equal existing word in `contents`, stranding one third of `Open1`'s spelling arena as dead unreachable bytes.
2. **Exact substring containment dominates Matchtig suffix-prefix overlap by > 12:1:** Across live distinct `LONG` words in `Open1(16)`, exact arbitrary substring containment (`SubstrDedup`) eliminates **`59.0%`** of live bytes (`-72.67%` vs `C0`: `44.20 -> 12.08 KiB/blk`), while greedy longest suffix-prefix merging (`P2_super`) adds only **`1.1%`** (`12.08 -> 11.60 KiB/blk`, `98.5%` of total savings is containment). In `Open2(16, 4)`, `SubstrDedup` captures **`92.5%`** of the reduction (`343.97 -> 240.06 KiB/blk`, `-30.2%`) and suffix-prefix overlap adds `2.4%` (`240.06 -> 231.67 KiB/blk`, `-32.65%`).
3. **Why zero-search endpoint-DAG subspan sharing (`P1_dag`) fails (`0.76%` ceiling):** Online right-spine/left-child rule-ID sharing captures only `2,241` hits (`-0.76%` bytes, `-1.58%` writes) in `Open1(16)` and *expands* `Open2(16, 4)` by `+3.86%` (`343.97 -> 357.26 KiB/blk`) because `98.9%` of exact substring containment crosses *different* endpoint rule IDs arising from independent BWT strips that spell overlapping JSON substrings. Content-blind DAG identity cannot discover cross-strip byte containment.
4. **Compactness + hot-tier locality rescues `Open2(16, 4)` oracle walk, while branch-free unification (`P4_unified`) is cleanly falsified:** Shrinking `Open2(16, 4)` `spelling` by `-32.65%` (`P2_super`) or isolating the top `85%` of `LONG` visits into a `94.5 KiB/blk` hot prefix (`P3_hottier`) delivers **`0.7053x–0.7288x`** vs `Open1(16) C0_flat` (`9/9` wins in all 4 `VALID` cells) and **`0.9233x–0.9676x`** over `Open2(16, 4) C0_flat` (`-3.7%..-7.9%`), beating pure frequency-sorting `A1_freq` (`0.9746x–0.9994x`). Conversely, `P4_unified` cuts descriptor bytes `-53%` (`18.32 -> 8.62 KiB/blk` in `Open1`; `52.86 -> 24.87 KiB/blk` in `Open2(16, 4)`) yet consistently regresses consumer CPU **`+4.9%..+7.4%`** on `Open1` and **`+3.7%..+9.7%`** vs `P2_super`/`P3_hottier` on `Open2(16, 4)` because every `<= 16 B` short word (`> 92%` of all visits) pays an extra indirect load from `spelling` instead of reading inline bytes directly from `inline16`.
5. **The `140x–450x` single-block packing cost wall:** Even though `P2_super` and `P3_hottier` save **`5.3–10.0 ms`** of consumer walk CPU across 116 held-out `Open2(16, 4)` blocks, constructing them post-hoc costs **`1,395.7 ms`** (`SubstrDedup`), **`2,238.8 ms`** (`P2_super`), and **`2,382.7 ms`** (`P3_hottier`) CPU—**`140x–450x`** larger than the consumer saving! Even pure visit-count frequency sorting (`A1_freq`, zero string search) costs **`24.0 ms`** (`2.4x–4.5x` over budget). Single-block decode therefore cannot pay for any post-construction string-matching packer.

---

## Stage 1: Exact Overlap, Containment & Locality Census

### Held-Out Wikidata (`heldout[117..233]`, 116 Open blocks, `stage1_census_heldout.tsv`)

| Regime | Visits (M) | Words/blk | LONG/blk | LONG vis % | Top-64 / Top-256 % | `desc` (KiB/b) | `C0` (KiB/b) | `A1_freq` live (KiB/b) | `P1_dag` (KiB/b) | `SubstrDedup` (KiB/b) | `P2_super` (KiB/b) | `P2` med tot (`<256K` vs `C0`) | `P3` tot / hot (KiB/b) | `P4` desc + spell (KiB/b) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|
| `open1_16` | 13.525 | 1,103.6 | 289.9 | 6.60% | 69.26% / 99.06% | 18.32 | 44.20 | 29.49 (`0.667x`) | 43.86 (`0.9924x`) | 12.08 (`0.2733x`) | 11.60 (`0.2624x`) | 30.3 (`116/116` vs `116/116`) | 16.24 / 9.58 | 8.62 + 12.89 (`0.344x`) |
| `open2_16_8` | 10.203 | 2,262.7 | 1,123.8 | 7.32% | 45.47% / 72.88% | 37.57 | 198.13 | — | 193.76 (`0.9779x`) | 144.80 (`0.7308x`) | 139.81 (`0.7056x`) | 181.5 (`113/116` vs `75/116`) | 147.60 / 31.84 | 17.68 + 142.08 (`0.678x`) |
| `open2_16_4` | 8.473 | 3,183.9 | 1,705.0 | 7.68% | 33.53% / 56.52% | 52.86 | 343.97 | 325.67 (`0.947x`) | 357.26 (`1.0386x`) | 240.06 (`0.6979x`) | 231.67 (`0.6735x`) | **290.9** (`32/116` vs `2/116`) | 245.12 / 94.53 | 24.87 + 235.10 (`0.655x`) |

### Train Split (`train[0..117]`, 117 Open blocks, `stage1_census_train.tsv`) & Guard Corpora

| Corpus / Regime | Blks | Words/b | LONG/b | `desc` (KiB/b) | `C0` (KiB/b) | `P1_dag` ratio | `Substr` ratio | `P2_super` (KiB/b, ratio) | `P2` med tot (`<256K` vs `C0`) | `P3` hot (KiB/b) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|
| `train` `open1_16` | 117 | 1,014.2 | 262.3 | 16.84 | 40.70 | `0.9925x` | `0.3158x` | 12.40 (`0.3046x`) | 30.0 (`117/117` vs `117/117`) | 9.84 |
| `train` `open2_16_8` | 117 | 2,020.4 | 988.1 | 33.54 | 174.49 | `0.9802x` | `0.7242x` | 121.85 (`0.6983x`) | 145.4 (`109/117` vs `108/117`) | 27.94 |
| `train` `open2_16_4` | 117 | 2,915.7 | 1,525.7 | 48.41 | 309.81 | `1.0378x` | `0.6933x` | 207.22 (`0.6689x`) | **248.9** (`66/117` vs `5/117`) | 77.41 |
| `guard_text` `open1_16` | 8 | 3,004.1 | 108.6 | 49.87 | 3.24 | `0.9888x` | `0.4656x` | 1.44 (`0.4438x`) | 53.9 (`8/8` vs `8/8`) | 1.31 |
| `guard_text` `open2_16_4` | 8 | 21,943.2 | 3,027.9 | 364.29 | 106.65 | `1.0024x` | `0.7705x` | 76.80 (`0.7202x`) | 446.0 (`0/8` vs `0/8`) | 53.61 |
| `guard_runs` `open1_16` | 1 | 276.0 | 0.0 | 4.58 | 0.00 | — | — | 0.00 | 4.6 (`1/1`) | 0.00 |
| `guard_records` `open1_16` | 8 | 256.0 | 0.0 | 4.25 | 0.00 | — | — | 0.00 | 4.2 (`8/8`) | 0.00 |

Note the structural contrast on `guard_text`: `Open2(16, 4)` explodes descriptor volume (`21,943` words/blk, `desc = 364.3 KiB/blk`), confirming that iterated `Open2` without an admission guard cannot be used on prose corpora.

---

## Stage 2: Prebuilt Oracle Consumer Dissection (`heldout[117..233]`)

### 2a. Paired Steal-Free CPU Timing (`n = 9` alternating rounds, 116 held-out blocks)

Every one of the `60` `(build × cache × arm)` cells is **`VALID`** (`IQR/median = 0.0063–0.0834 <= 0.10`). Ratios are paired round-by-round medians with 4,000-sample bootstrap 95% CIs vs `open1:c0_flat`.

| Arm | `spell` (KiB) | `desc` (KiB) | `def WARM` ms (`vs o1:c0`) | `def COLD64M` ms (`vs o1:c0`, 95% CI) | `JCC WARM` ms (`vs o1:c0`) | `JCC COLD64M` ms (`vs o1:c0`, 95% CI) |
|---|---:|---:|---:|---:|---:|---:|
| `open1:c0_flat` | 5,126.8 | 2,125.3 | 159.03 (`1.0000x`) | 161.55 (`1.0000x`) | 152.11 (`1.0000x`) | 154.96 (`1.0000x`) |
| `open1:a1_freq` | 3,421.3 | 2,125.3 | 159.39 (`1.0023x`) | 161.07 (`0.9845x [0.911,1.102]`) | 151.74 (`0.9976x`) | 153.79 (`0.9824x [0.961,1.011]`) |
| `open1:p1_dag` | 5,087.7 | 2,125.3 | 162.44 (`0.9999x`) | 159.83 (`1.0012x [0.906,1.057]`) | 154.52 (`1.0156x`) | 153.94 (`0.9915x [0.949,1.023]`) |
| `open1:p2_super` | 1,345.4 | 2,125.3 | 161.59 (`1.0152x`) | 157.76 (`1.0021x [0.890,1.053]`) | 151.84 (`0.9905x`) | 152.83 (`0.9800x [0.914,1.009]`) |
| `open1:p3_hottier` | 1,884.3 | 2,125.3 | 158.42 (`0.9968x`) | 162.63 (`1.0197x [0.887,1.055]`) | 149.96 (`1.0009x`) | 153.45 (`0.9694x [0.931,1.054]`) |
| `open1:p4_unified` | 1,494.8 | 1,000.1 | 171.72 (`1.0679x`) | 167.93 (`1.0739x [0.936,1.099]`) | 159.24 (`1.0494x`) | 162.44 (`1.0485x [0.984,1.057]`) |
| `open2_8:c0_flat` | 22,983.3 | 4,357.5 | 131.90 (`0.8059x`) | 132.27 (`0.8319x [0.743,0.890]`) | 125.92 (`0.8177x`) | 130.09 (`0.8225x [0.758,0.893]`) |
| `open2_8:p2_super` | 16,217.7 | 4,357.5 | 127.71 (`0.8013x`) | 131.12 (`0.8143x [0.742,0.846]`) | 123.88 (`0.8148x`) | 123.52 (`0.7945x [0.733,0.822]`) |
| `open2_8:p3_hottier` | 17,121.2 | 4,357.5 | 129.18 (`0.8159x`) | 131.97 (`0.8221x [0.734,0.900]`) | 124.15 (`0.8111x`) | 125.53 (`0.8120x [0.749,0.849]`) |
| `open2_8:p4_unified` | 16,481.2 | 2,050.6 | 137.77 (`0.8584x`) | 135.88 (`0.8489x [0.752,0.899]`) | 129.20 (`0.8350x`) | 132.45 (`0.8514x [0.781,0.909]`) |
| `open2_4:c0_flat` | 39,900.6 | 6,131.6 | 121.86 (`0.7547x`) | 126.62 (`0.7533x [0.708,0.824]`) | 116.25 (`0.7725x`) | 116.35 (`0.7485x [0.698,0.781]`) |
| `open2_4:a1_freq` | 37,777.4 | 6,131.6 | 119.10 (`0.7359x`) | 119.22 (`0.7517x [0.690,0.768]`) | 117.12 (`0.7708x`) | 117.58 (`0.7574x [0.710,0.775]`) |
| **`open2_4:p2_super`** | **26,873.5** | **6,131.6** | 118.81 (`0.7505x`) | **117.16 (`0.7288x [0.694,0.741]`)** | **111.93 (`0.7329x`)** | **111.01 (`0.7053x [0.668,0.720]`)** |
| **`open2_4:p3_hottier`** | **28,433.6** | **6,131.6** | **114.32 (`0.7080x`)** | **116.65 (`0.7089x [0.669,0.753]`)** | 114.80 (`0.7410x`) | **112.07 (`0.7086x [0.678,0.776]`)** |
| `open2_4:p4_unified` | 27,271.1 | 2,885.5 | 125.40 (`0.7843x`) | 123.18 (`0.7423x [0.711,0.809]`) | 116.04 (`0.7568x`) | 115.76 (`0.7430x [0.699,0.765]`) |

Within-regime paired ratios (`open2_4:*` vs `open2_4:c0_flat`):
- **`p2_super`:** `0.9538x [0.899, 0.997]` (`def COLD64M`, `9/9`), `0.9423x [0.919, 0.967]` (`JCC COLD64M`, `8/9`), `0.9603x [0.931, 0.964]` (`JCC WARM`, `9/9`).
- **`p3_hottier`:** `0.9478x [0.894, 0.963]` (`def WARM`, `9/9`), `0.9233x [0.914, 0.985]` (`def COLD64M`, `9/9`), `0.9632x [0.934, 0.997]` (`JCC WARM`, `8/9`), `0.9676x [0.909, 1.036]` (`JCC COLD64M`, `7/9`).
- **`a1_freq` (pure locality control):** `0.9746x–0.9994x` (`5/9–7/9`), confirming that overlap compactness (`p2_super`/`p3_hottier`) contributes genuine cache-working-set savings beyond frequency sorting alone.

### 2b. Deterministic Valgrind Callgrind Cache Dissection (`heldout[117..133]`, 16 held-out blocks, `stage2_callgrind_heldout16.tsv`)

Collected via `--tool=callgrind --cache-sim=yes --collect-atstart=no --toggle-collect="*run_oracle_pass*" --I1=32768,8,64 --D1=32768,8,64` on prebuilt fixtures (`cg-dump`/`cg-run`) at both Comet Lake's `256 KiB` private L2 (`--LL=262144,8,64`) and 8-worker `2 MiB` L3 slice (`--LL=2097152,16,64`):

| Arm | `walk_Ir` (M, `vs o1:c0`) | `walk_D1mr` (M) | `L2_256K DLmr` (`vs o1:c0` / `vs reg:c0`) | `L3_2M DLmr` (`vs o1:c0` / `vs reg:c0`) | `spell` (KiB) | `desc` (KiB) |
|---|---:|---:|---:|---:|---:|---:|
| `open1:c0_flat` | 56.89 (`1.000x`) | 2.306 | 1,080,373 (`1.000x` / `1.000x`) | 107,912 (`1.000x` / `1.000x`) | 708.4 | 277.1 |
| `open1:p2_super` | 56.89 (`1.000x`) | 2.258 | 1,049,696 (`0.972x` / `0.972x`) | 103,529 (`0.959x` / `0.959x`) | 190.3 | 277.1 |
| `open1:p4_unified` | **66.73 (`1.173x`)** | 2.218 | 1,030,820 (`0.954x` / `0.954x`) | 101,844 (`0.944x` / `0.944x`) | 213.0 | 130.4 |
| `open2_8:c0_flat` | 43.00 (`0.756x`) | 1.939 | 967,805 (`0.896x` / `1.000x`) | 119,552 (`1.108x` / `1.000x`) | 2,936.1 | 544.6 |
| **`open2_8:p2_super`** | **43.00 (`0.756x`)** | 1.914 | 933,474 (`0.864x` / `0.965x`) | **108,343 (`1.004x` / `0.906x`)** | 2,131.2 | 544.6 |
| `open2_4:c0_flat` | 37.83 (`0.665x`) | 1.818 | 955,272 (`0.884x` / `1.000x`) | 141,546 (`1.312x` / `1.000x`) | 5,036.9 | 747.4 |
| `open2_4:a1_freq` | 37.83 (`0.665x`) | 1.814 | 949,283 (`0.879x` / `0.994x`) | 141,031 (`1.307x` / `0.996x`) | 4,811.4 | 747.4 |
| **`open2_4:p2_super`** | **37.83 (`0.665x`)** | 1.792 | **908,100 (`0.841x` / `0.951x`)** | **119,465 (`1.107x` / `0.844x`)** | 3,336.5 | 747.4 |
| **`open2_4:p3_hottier`** | **37.83 (`0.665x`)** | 1.794 | **910,416 (`0.843x` / `0.953x`)** | **122,412 (`1.134x` / `0.865x`)** | 3,549.1 | 747.4 |
| `open2_4:p4_unified` | **43.60 (`0.766x`, `1.153x reg`)** | 1.771 | 893,262 (`0.827x` / `0.935x`) | 114,181 (`1.058x` / `0.807x`) | 3,387.7 | 351.7 |

This deterministic profile resolves all three Stage 2 mechanisms from first principles:
1. **Why `Open1(16)` packing is flat:** `open1:p2_super` runs identical `Ir` (`56.89M`) and trims `L2_256K DLmr` by only `-2.8%` (`-4.1%` at `L3_2M`) because `44 KiB/blk` is already L2-resident.
2. **Why `P2_super` and `P3_hottier` beat both `Open2(16, 4) C0_flat` and pure locality sort `A1_freq`:** At identical `Ir = 37.83M` (`-33.5%` vs `Open1`), `A1_freq` reduces `L2_256K DLmr` by only `-0.6%` and `L3_2M DLmr` by `-0.4%`, whereas `P2_super` slashes `L2_256K DLmr` by **`-4.9%`** (`-15.9%` vs `Open1`) and `L3_2M DLmr` by **`-15.6%`** (`141,546 -> 119,465`), while `P3_hottier` cuts `L2_256K` `-4.7%` and `L3_2M` `-13.5%`. On `Open2(16, 8)`, `P2_super` brings `L3_2M DLmr` all the way back to `Open1` parity (`108,343` vs `107,912`, `1.004x`) at `-24.4%` instructions.
3. **Why `P4_unified` regresses CPU:** Removing the `inline16` fast path adds **`+17.3%`** (`+9.83M`) instructions on `Open1` and **`+15.3%`** (`+5.78M`) on `Open2(16, 4)`, outweighing its `-1.6%..-4.6%` `L2_256K` miss reduction.

---

## Stage 3: Paid Online Composition & Packing Cost Wall

### 3a. Paid Online `DagSubspan` (`o1_dag` vs `o1_c0`, `heldout[117..233]` + `guard_text`)

| Cell | `o1_c0` tot / bld / wlk (ms) | `o1_dag` tot / bld / wlk (ms) | Paired `tot` ratio (95% CI, wins) | `spell` (KiB) | `writes` (KiB) | `peak_scratch` (KiB) | `dag_hits` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `def WARM` | 420.86 / 253.66 / 135.85 | 432.32 / 250.60 / 142.14 | `1.0204x [1.005,1.071]` (`1/9`) | 5,126.8 -> 5,087.7 | 5,169.4 -> 5,087.7 | 2,587.7 -> 2,841.6 (`+9.8%`) | 2,241 |
| `def COLD64M` | 427.72 / 258.80 / 130.09 | 430.06 / 257.39 / 134.39 | `1.0055x [0.998,1.024]` (`2/9`) | 5,126.8 -> 5,087.7 | 5,169.4 -> 5,087.7 | 2,587.7 -> 2,841.6 (`+9.8%`) | 2,241 |
| `JCC WARM` | 387.53 / 232.87 / 125.90 | 395.36 / 231.31 / 128.99 | `1.0226x [1.005,1.041]` (`1/9`) | 5,126.8 -> 5,087.7 | 5,169.4 -> 5,087.7 | 2,587.7 -> 2,841.6 (`+9.8%`) | 2,241 |
| `JCC COLD64M` | 414.08 / 240.61 / 142.44 | 421.94 / 249.88 / 134.43 | `1.0092x [0.991,1.032]` (`4/9`) | 5,126.8 -> 5,087.7 | 5,169.4 -> 5,087.7 | 2,587.7 -> 2,841.6 (`+9.8%`) | 2,241 |
| `guard_text` (`def WARM`) | 108.44 / 62.68 / 41.06 | 109.08 / 57.09 / 40.01 | `0.9824x [0.955,1.064]` (`3/5`) | 26.0 -> 25.7 | 26.1 -> 25.7 | 4,840.3 -> 5,067.7 (`+4.7%`) | 21 |

### 3b. Measured Post-Construction Packing Cost vs Oracle Break-Even Budget (`stage3_pack_cost_heldout.tsv`, `n = 5`, 116 held-out blocks)

| Regime | Packer | Pack CPU med (ms) | Pack min–max (ms) | `spell` (KiB) | Oracle walk saving vs `c0_flat` (ms) | Over-budget ratio |
|---|---|---:|---:|---:|---:|---:|
| `open1_16` | `a1_freq` | 4.01 | 3.99–5.58 | 3,421.3 | `~0–1.2 ms` | `> 3.3x` |
| `open1_16` | `substr_only` | 114.82 | 111.97–117.87 | 1,401.2 | `~0–3.8 ms` | `> 30x` |
| `open1_16` | `p2_super` | 156.05 | 155.77–165.44 | 1,345.4 | `~0–3.8 ms` | `> 41x` |
| `open1_16` | `p3_hottier` | 220.72 | 218.81–242.33 | 1,884.3 | `~0–2.1 ms` | `> 100x` |
| `open1_16` | `p4_unified` | 343.48 | 337.73–394.82 | 1,494.8 | negative (`-7.5..-12.7 ms`) | strictly dominated |
| `open2_16_4` | `a1_freq` | 24.02 | 20.00–24.93 | 37,777.4 | `0–7.4 ms` | `>= 3.2x` |
| `open2_16_4` | `substr_only` | **1,395.66** | 1,373.46–1,446.72 | 27,846.6 | `5.3–10.0 ms` | **`140x–263x`** |
| `open2_16_4` | `p2_super` | **2,238.77** | 2,221.47–2,299.72 | 26,873.5 | `5.3–9.5 ms` | **`236x–422x`** |
| `open2_16_4` | `p3_hottier` | **2,382.68** | 2,361.85–2,454.79 | 28,433.6 | `4.3–10.0 ms` | **`238x–554x`** |
| `open2_16_4` | `p4_unified` | 3,763.49 | 3,702.47–3,815.26 | 27,271.1 | `0.2–3.4 ms` | `> 1,100x` |

---

## Caveats & Scope Boundaries

1. **Host vs target microarchitecture:** Wall/CPU timings were collected on a 2-vCPU Haswell-class Linux VM using `CLOCK_THREAD_CPUTIME_ID` / `/proc/thread-self/schedstat` with steal-free validity checks (`IQR/median <= 0.10`), not on the i9-10900K target. Relative cache effects at Comet Lake's `256 KiB` private L2 are verified directly via deterministic Valgrind Callgrind (`--LL=262144,8,64`).
2. **Scoped single-block obstruction, not a universal impossibility:** Rule 3's obstruction applies to single-block post-hoc packing and content-blind DAG rule-ID sharing inside `Open1(16)` / `Open2(16, 4)`. Two genuinely distinct next levers remain open:
   - **Zero-cost dead-memo fix in `src/open/endpoint.rs:559-564`:** reclaiming the `33.3%` stranded duplicate bytes in `Open1(16)` (`5,126.8 -> 3,421.3 KiB`) via reference-counted or live-only truncation costs zero string search (a standalone, tiny candidate for production `Open1` if i9-10900K L2 residency / allocation savings justify it).
   - **Construction-free / cross-block or band-native representation:** because `Open2(16, 4)` already saves `-37.4%` navigation visits and `P2_super`/`P3_hottier` prove an additional `-4%..-8%` oracle walk gain (`0.705x–0.709x` vs `Open1`), any future mechanism that achieves compact `Open2`-like return-word storage *without* post-hoc string search (e.g., amortized across similar Wikidata blocks or constructed directly from BWT-ordered suffix intervals) would recover that headroom.

---

## Reproduction

```bash
# Build default and JCC-32B standalone probe binaries
cargo build --release --manifest-path research/composition-probes/overlap-packed-spelling/Cargo.toml
RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" \
  cargo build --release --manifest-path research/composition-probes/overlap-packed-spelling/Cargo.toml \
  --target-dir target/overlap-jcc32

# Rule 0 exactness & unit tests
cargo test --release --manifest-path research/composition-probes/overlap-packed-spelling/Cargo.toml
cargo clippy --release --all-targets --manifest-path research/composition-probes/overlap-packed-spelling/Cargo.toml -- -D warnings
BIN=research/composition-probes/overlap-packed-spelling/target/release/overlap-packed-spelling
$BIN verify target/corpora/wikidata.bz2 target/corpora/gen/text.bz2 target/corpora/gen/runs.bz2 \
  target/corpora/gen/records.bz2 target/corpora/gen/random.bz2 target/corpora/gen/pattern.bz2 target/corpora/gen/onebyte.bz2

# Stage 1 census, Stage 2 oracle & Callgrind, Stage 3 paid & packing cost
$BIN census target/corpora/wikidata.bz2 heldout > data/stage1_census_heldout.tsv
$BIN oracle target/corpora/wikidata.bz2 heldout 9 cold64m \
  open1:c0_flat,open1:a1_freq,open1:p1_dag,open1:p2_super,open1:p3_hottier,open1:p4_unified,open2_8:c0_flat,open2_8:p2_super,open2_8:p3_hottier,open2_8:p4_unified,open2_4:c0_flat,open2_4:a1_freq,open2_4:p2_super,open2_4:p3_hottier,open2_4:p4_unified
python3 research/composition-probes/overlap-packed-spelling/run_callgrind.py \
  $BIN target/corpora/wikidata.bz2 heldout:16 data/stage2_callgrind_heldout16.tsv
$BIN paid target/corpora/wikidata.bz2 heldout 9 cold64m
$BIN pack-cost target/corpora/wikidata.bz2 heldout 5

# Verify archived raw TSV digests
(cd research/composition-probes/overlap-packed-spelling && sha256sum -c data/MANIFEST.sha256)
```
