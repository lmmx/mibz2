# Results: Overlap-Packed & DAG-Inherited Flat Spelling Arenas

- **Investigation:** `decoder-composition--overlap-packed-flat-spelling` (programme `decoder-composition`)
- **Base `origin/master`:** `2d1c5107f744c56073466b109eee323f87fba1b4`
- **Frozen protocol:** [`PROTOCOL.md`](PROTOCOL.md) @ `2c5bfb36c235ae19952b30bce5910f92012e1876` (SHA-256 `9082b71a154150760f8e47bbc521497548050e3526edc07b7a614af4f1be2fd0`)
- **Frozen Stage 3 implementation:** `22cdc23887d4598c1c7c87609ae4b4074c7959e1` (`#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` 9/9 PASS)
- **Pinned binaries (`data/binaries.sha256`):**
  - `default`: `a84da8b6efb13cf6bd9d6ca240110d6f958b0b98cc699b4b480900c2b99f2809`
  - `JCC-32B`: `745161e9395475e937ec5897d151f2d01afdc6145a0b7f95021d9868faae9837`
- **Primary corpus:** Canonical `wikidata.bz2` (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 233 Open-admitted blocks): train `wikidata[0..117]` (117 blocks), held-out `wikidata[117..233]` (116 blocks, 104.4 MB).
- **Host caveat:** Timing measured on a shared 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d / 256 KiB L2 / 45 MiB L3) using pinned `taskset -c 0` `/proc/thread-self/schedstat` thread-CPU time (immune to host steal; 28/28 held-out panels `VALID`, `c0_spread = 1.03–1.18`), paired with deterministic Valgrind Callgrind simulations matching Intel i9-10900K cache geometry (`32 KiB 8-way L1d`, `256 KiB 4-way L2`, `2 MiB 16-way 8W-slice L3`).

## Executive Disposition (Frozen Rules 0, A, B, C)

| Rule | Criterion (`PROTOCOL.md`) | Verdict | Summary |
|---|---|---|---|
| **Rule 0** | 100% exact word tables + decoded output + safety | **PASS** | `14,084/14,084` binary $n=1..=6$, `6,990/6,990` Wikidata (`233/233` blocks), `168/168` guards (`24/24` blocks), `9/9` unit tests, `0` failures. |
| **Rule A** | Held-out packed/unpacked `<= 0.75x` in R2 or R3 | **PASS (R1/R2) / FAIL (R3)** | `S1`/`S2` shrink live `LONG` spelling to `0.410x`/`0.394x` in `Open^1(16)`, `0.449x`/`0.432x` in `Open^1(4)`, and `0.737x`/`0.715x` in `Open^2(16,4)` (`325.7 -> 232.9 KiB/blk`, below 256 KiB L2). On `R3 top_3gram`, packing yields **`0.9998x`** (`0` overlap merges `>= 4`). |
| **Rule B** | Held-out `E_cpu <= 0.92x S0` (`>= 3/4` cells, zo) & `>= 15%` L2 `DLmr` drop; Open² rescue `<= 0.90x Open^1(16)` | **FAIL (0/4 cells)** | Even with `-29%..-61%` smaller spelling arenas and `-14.1%` L3_2M misses on `Open^2`, oracle `E_cpu` improves by only `-0.5%..-4.9%` (`0/4` disjoint) and L2_256K `DLmr` drops only `-3.8%..-6.3%`. `Open^2(16,4)` still trails `Open^1(4)` (`109–115 ms` vs `101–105 ms`; `321k` vs `298k` L2 misses). |
| **Rule C** | Paid `S5` `mat_cpu <= 0.90x`, `(mat+E)_cpu <= 0.95x` (`>= 3/4` cells, zo) | **FAIL (0/4 cells)** | `S5a_topdown` (zero-dead-byte truncation + right-spine memo refresh) cuts raw `Open^1` spelling by **`-33.8%`** (`Open^1(16)`) and **`-37.0%`** (`Open^1(4)`), but sorting pending `LONG` bands makes paid `C+E` `1.003x–1.029x` (`S0`). On `R3 top_3gram`, `S5` gets `0` DAG hits and regresses paid `C+E` by `1.108x–1.226x` (disjoint in `4/4` cells). |

## 1. Q1 — Structural Overlap, Containment & Exact Prefix/Suffix Anatomy (Held-Out `wikidata[117..233]`)

Data: [`data/census_heldout.tsv`](data/census_heldout.tsv) and [`data/anatomy_heldout.tsv`](data/anatomy_heldout.tsv) (reproducing [`data/census_train.tsv`](data/census_train.tsv) and [`data/anatomy_train.tsv`](data/anatomy_train.tsv) to 3 significant figures).

| Regime | Visits (`LONG` %) | Live words | Raw (KiB/b) | Live dedup `S0` (KiB/b) | `S1` contain (ratio) | `S2` ov>=4 (ratio, merges) | `S3` hot90 (ratio, hot KiB/b) | Exact prefix % / suffix % | Paid `S5a` vs raw (hits) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `R1_open16` | 13.53M (6.5%) | 33,604 | 44.2 | 29.5 | **12.1 (0.4097x)** | **11.6 (0.3939x, 1,104)** | 12.6 (0.4263x, **10.6**) | 41.77% / 17.36% | **0.6621x** (2,241) |
| `R2a_open4` | 8.49M (7.8%) | 78,973 | 161.1 | 102.5 | **46.0 (0.4488x)** | **44.2 (0.4316x, 2,984)** | 48.1 (0.4696x, **38.9**) | 36.63% / 17.42% | **0.6301x** (8,164) |
| `R2b_open2(16,4)` | 8.47M (7.4%) | 197,781 | 327.7 | 325.7 | **240.1 (0.7371x)** | **232.9 (0.7151x, 10,582)** | 240.8 (0.7393x, **96.7**) | 21.37% / 7.25% | 1.0000x (0) |
| `R3_top3gram` | 2.83M (100%) | 422,682 | 186.2 | 186.2 | 186.1 (0.9998x) | 186.1 (0.9998x, **0**) | 186.1 (0.9998x, **50.8**) | **0.01% / 0.01%** | 1.0000x (0) |

### Three Structural Laws Established by Q1

1. **Containment Dominates Suffix-Prefix Chaining on Open Dictionaries (`S1` vs `S2`):**
   On all three Open regimes, exact proper-substring containment (`S1`) delivers `92%–97%` of total achievable compaction (`-59.0%` on `Open^1(16)`, `-55.1%` on `Open^1(4)`, `-26.3%` on `Open^2(16,4)`). Matchtigs-style suffix-prefix overlap chaining (`S2`, `min_ov=4`, or even `min_ov=2`) adds only `+1.58..+2.20` percentage points beyond `S1`. Zero-probe-cap lexicographic sorting confirms the redundancy is predominantly **prefix + suffix containment** (`41.8% + 17.4%` on `Open^1(16)`, `36.6% + 17.4%` on `Open^1(4)`).
2. **Hidden Dead-Memo Leak in Shipped `endpoint.rs` (`33.3%–36.2%` of Raw Spelling):**
   On `Open^1(16)` and `Open^1(4)`, `33.3%` (`44.2 -> 29.5 KiB/blk`) and `36.2%` (`161.1 -> 102.5 KiB/blk`) of `perm.spelling` consists of dead unreferenced bytes left behind whenever `Dictionary::code` finds an exact duplicate in `contents[]` and only pops the trailing byte (`self.spelling.pop()`) to protect freshly memoized child offsets. Tracking `(rule_idx, rel_off)` in a small scratch vector (`rel_memos`), remapping child pointers to `old_start + rel_off`, and truncating cleanly eliminates `100%` of these dead bytes online, yielding **`-33.8%`** (`Open^1(16)`) and **`-37.0%`** (`Open^1(4)`) raw spelling reduction in `S5a_topdown` (with an additional `83.6 KiB` / `377.0 KiB` saved via right-spine DAG span inheritance).
3. **Single `k`-Gram Sentinel Zero-Overlap Theorem (`R3 top_3gram_flat_c32`):**
   Every surviving return word of a single 3-gram sentinel `s = (b0,b1,b2)` starts/ends at `s` and contains **zero internal occurrences of `s`**. Consequently, any suffix-prefix overlap of length `>= 3` or non-zero-offset substring containment is mathematically impossible. Zero-probe-cap exact lexicographic sorting confirms `0.011%` prefix and `0.009%` suffix containment across all `422,682` held-out words (`0` overlap merges `>= 4`; `6 B` saved at `min_ov=2`; `0` DAG inheritance hits). Overlap packing is structurally dead on `top_3gram`; only visit-frequency skew (`90%` of visits concentrated into `50.8 KiB/blk` vs `186.2 KiB/blk`, `3.66x`) exists.

## 2. Q2 — Oracle Consumer Speed & Deterministic Cache Dissection (`wikidata[117..233]`)

### Pinned Thread-CPU Ratios (`E_cpu / E_cpu(S0)`, 4 Held-Out Cells, `n=7`, 28/28 `VALID`)

Data: [`data/heldout_default_warm.tsv`](data/heldout_default_warm.tsv), [`data/heldout_default_cold64m.tsv`](data/heldout_default_cold64m.tsv), [`data/heldout_jcc32_warm.tsv`](data/heldout_jcc32_warm.tsv), [`data/heldout_jcc32_cold64m.tsv`](data/heldout_jcc32_cold64m.tsv).

| Regime | Cell | `S0` (ms) | `S1` contain | `S2` matchtig | `S3` hotcold | `S4` hotonly | `S3 / S4` |
|---|---|---:|---:|---:|---:|---:|---:|
| `R1_open16` | `def WARM` | 157.38 | 0.9863x | 0.9882x | 0.9978x | 1.0069x | 0.9910x |
| `R1_open16` | `def COLD64M` | 161.61 | 0.9917x | 0.9935x | 0.9952x | 1.0108x | 0.9846x |
| `R1_open16` | `jcc32 WARM` | 157.55 | 0.9699x | 0.9852x | 0.9736x | 0.9968x | 0.9767x |
| `R1_open16` | `jcc32 COLD64M` | 151.17 | 1.0021x | 1.0085x | 0.9994x | 1.0040x | 0.9954x |
| `R2a_open4` | `def WARM` | 107.02 | 0.9730x | 0.9587x | 0.9736x | 1.0067x | 0.9671x |
| `R2a_open4` | `def COLD64M` | 107.90 | 0.9727x | 0.9592x | 0.9858x | 0.9718x | 1.0144x |
| `R2a_open4` | `jcc32 WARM` | 105.55 | 0.9633x | 0.9941x | 0.9860x | 1.0278x | 0.9593x |
| `R2a_open4` | `jcc32 COLD64M` | 104.31 | 0.9700x | 0.9858x | 0.9895x | 1.0070x | 0.9826x |
| `R2b_open2` | `def WARM` | 118.67 | 0.9701x | 0.9686x | 0.9644x | 1.0121x | 0.9529x |
| `R2b_open2` | `def COLD64M` | 121.34 | 0.9563x | 0.9715x | 0.9629x | 0.9905x | 0.9721x |
| `R2b_open2` | `jcc32 WARM` | 117.80 | 0.9645x | 0.9752x | 0.9660x | 0.9926x | 0.9732x |
| `R2b_open2` | `jcc32 COLD64M` | 114.65 | 0.9753x | 0.9513x | 0.9534x | 1.0315x | 0.9243x |
| `R3_top3gram` | `def WARM` | 40.68 | 1.0316x | 1.0109x | 0.9765x | 1.0123x | 0.9646x |
| `R3_top3gram` | `def COLD64M` | 40.09 | 0.9994x | 1.0388x | 0.9977x | 1.0039x | 0.9938x |
| `R3_top3gram` | `jcc32 WARM` | 39.48 | 1.0153x | 1.0528x | 1.0266x | 1.0155x | 1.0109x |
| `R3_top3gram` | `jcc32 COLD64M` | 40.10 | 0.9976x | 0.9990x | 0.9978x | 1.0056x | 0.9922x |

### Deterministic Valgrind Callgrind i9-10900K Cache Dissection (`data/callgrind_heldout.tsv`)

Simulated on held-out Wikidata Open blocks (`32 KiB 8-way L1d`, `256 KiB 4-way L2`, `2 MiB 16-way 8W-slice L3`):

| Regime | Cache | `S0` `D1mr` / `DLmr` | `S1` `DLmr` | `S2` `DLmr` | `S3` `DLmr` | `S4` `D1mr` / `DLmr` |
|---|---|---:|---:|---:|---:|---:|
| `R1_open16` | `L2_256K` | 824,145 / 413,094 | 399,069 (0.9660x) | 397,268 (0.9617x) | 398,014 (0.9635x) | 818,899 / 408,786 (0.9896x) |
| `R2a_open4` | `L2_256K` | 586,750 / 298,024 | 280,588 (0.9415x) | 279,214 (0.9369x) | 280,054 (0.9397x) | 584,736 / 296,288 (0.9942x) |
| `R2b_open2` | `L2_256K` | 609,002 / 334,656 | 322,730 (0.9644x) | 321,883 (0.9618x) | 320,949 (0.9590x) | 607,966 / 331,884 (0.9917x) |
| `R2b_open2` | `L3_2M` | 609,002 / 51,351 | — | **44,090 (0.8586x)** | **44,650 (0.8695x)** | 607,966 / 51,339 (0.9998x) |
| `R3_top3gram` | `L2_256K` | 130,061 / 38,582 | 39,324 (1.0192x) | 39,127 (1.0141x) | 37,815 (0.9801x) | **119,349 (-8.2%)** / 38,007 (0.9851x) |
| `R3_top3gram` | `L3_2M` | 130,061 / 21,464 | — | 21,830 (1.0171x) | 21,733 (1.0125x) | 119,349 / 21,806 (1.0159x) |

**Causal Dissection Conclusions:**
- **Why `Open^2(16,4)` is NOT rescued by overlap packing:** Even though `S2`/`S3` cut `Open^2`'s `L3_2M` misses by **`-14.1%` / `-13.0%`** (confirming real spelling-arena spillover into L3 is removed), `LONG` visits represent only **`7.4%`** of all walk visits (`627k / 8.47M`). Roughly `88%` of `L2_256K` read misses (`~290k / 335k`) originate in `edges`, `inline16`, and `lens`—so shrinking `spelling` can only cut total `L2_256K` misses by **`-4.1%`** (`334.7k -> 320.9k`), leaving `Open^2(16,4)` strictly behind unpacked `Open^1(4)` (`298.0k` L2 misses, `104–108 ms` vs `109–115 ms`).
- **Compactness vs Locality (`S2/S0` vs `S4/S0` vs `S3/S4`):** On Open regimes (`R1`/`R2a`/`R2b`), pure frequency sorting (`S4_hotonly`) achieves essentially zero cache reduction (`0.990x–0.994x` L2 `DLmr`, `1.000x` L3 `DLmr`), proving the `-3.8%..-6.3%` L2 and `-14.1%` L3 miss drop comes from **actual byte compaction (`S1`/`S2`/`S3`)**, not reordering. On `R3 top_3gram`, the opposite occurs: because byte compaction is `0.02%`, length-sorted `S1`/`S2` **regress** L1d `D1mr` (`+1.6%`) and L2 `DLmr` (`+1.4%..+1.9%`) by breaking BWT-band locality, whereas pure frequency clustering (`S4_hotonly`) cuts L1d `D1mr` by **`-8.2%`** (`130.1k -> 119.3k`).

## 3. Q3 — Paid Online Zero-Search DAG Span Inheritance (`wikidata[117..233]`)

| Panel | Arm | Spelling (KiB/b) | `def WARM` | `def COLD64M` | `jcc32 WARM` | `jcc32 COLD64M` |
|---|---|---:|---:|---:|---:|---:|
| `Q3_R1_open16` | `S0_std` | 44.2 | 275.93 ms (1.000x) | 273.24 ms (1.000x) | 250.55 ms (1.000x) | 246.28 ms (1.000x) |
| `Q3_R1_open16` | `S5a_topdown` | **29.3 (0.662x)** | 281.38 ms (1.020x) | 275.20 ms (1.007x) | 251.51 ms (1.004x) | 251.29 ms (1.020x) |
| `Q3_R1_open16` | `S5b_topdown_hot` | 29.3 (0.664x) | 283.91 ms (1.029x) | 278.90 ms (1.021x) | 252.58 ms (1.008x) | 249.74 ms (1.014x) |
| `Q3_R2a_open4` | `S0_std` | 161.1 | 352.99 ms (1.000x) | 346.47 ms (1.000x) | 350.39 ms (1.000x) | 317.45 ms (1.000x) |
| `Q3_R2a_open4` | `S5a_topdown` | **101.5 (0.630x)** | 363.36 ms (1.029x) | 354.96 ms (1.025x) | 358.55 ms (1.023x) | 318.32 ms (1.003x) |
| `Q3_R2a_open4` | `S5b_topdown_hot` | 103.1 (0.640x) | 361.83 ms (1.025x) | 361.10 ms (1.042x) | 359.09 ms (1.025x) | 327.14 ms (1.031x) |
| `Q3_R3_top3gram` | `v5h_s0_band` | 186.2 | 527.44 ms (1.000x) | 530.81 ms (1.000x) | 501.83 ms (1.000x) | 504.11 ms (1.000x) |
| `Q3_R3_top3gram` | `v5h_s5a_td` | 186.2 (1.000x) | 595.13 ms (1.128x zo) | 590.95 ms (1.113x) | 556.02 ms (1.108x zo) | 566.46 ms (1.124x zo) |
| `Q3_R3_top3gram` | `v5h_s5b_td_sm` | 186.2 (1.000x) | 612.92 ms (1.162x zo) | 609.51 ms (1.148x zo) | 583.84 ms (1.163x zo) | 580.76 ms (1.152x zo) |
| `Q3_R3_top3gram` | `v5h_s5c_td_hot` | 189.8 (1.019x) | 646.59 ms (1.226x zo) | 638.31 ms (1.203x zo) | 602.75 ms (1.201x zo) | 607.69 ms (1.206x zo) |

## 4. Scoped Guidance for Next Work

1. **Do not invest in overlap-packed / Matchtigs flat spelling arenas to rescue `Open^2(16,4)` or accelerate `Open^1(16)` / `top_3gram_flat_c32` walks.** The ceiling on `Open` walks is capped at `<= 5%` even with a free offline packer because `92–94%` of visits are `inline16` and `~88%` of L2 misses are on `edges` + `inline16`; on `top_3gram`, single-3-gram sentinel geometry eliminates overlap and containment (`0.02%`) mathematically.
2. **Do not pursue top-down DAG band sorting in `v5h_fused_surgical` (`top_3gram`)** (`0` hits, `+11%..+23%` paid `C+E` regression).
3. **Only narrow follow-ups remaining:**
   - **Zero-sort dead-byte cleanup in `src/open/endpoint.rs`** (`rel_memos` remap + `truncate(start)` in standard band order, eliminating `33–36%` dead spelling bytes with zero sorting cost, purely as a memory-footprint improvement if desired).
   - **Content-defined minimizer phrase boundaries** (the separate conjecture in `pandedup-spectrum-spelling/findings.tsv` line 10) were not tested here and remain an independent open question.
