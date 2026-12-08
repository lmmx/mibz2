# Constructor Receipt: First Exact Online Baseline for `top_3gram_flat_c32_1lane` (`v0_fl_chase`, `v1_back_trie`, `v2_back_trie_mlp4`)

- **Date:** 2026-12-01
- **Claim:** `permutation-constructor-golf`
- **Target product:** `top_3gram_flat_c32_1lane` (prebuilt witness in [`2026-12-01-kgram-flat-frontier.md`](../products/2026-12-01-kgram-flat-frontier.md), PR #2109): exact BWT forward first-return map on `A = I(top_3gram) U {orig_ptr}` (`4 B/anchor` packed `edges`, `8 B/word` packed `(len, start)` `spans`, 32-byte padded `spelling`, 1-lane zero-`memcpy` `consume_flat_c32_1lane` consumer, gated to `Open`-regime `r/n < 0.21` blocks).
- **Kind:** `online` (unpriced first-baseline receipt; **not** a price-linked `frontier/atlas/catalog.json` row — `permutation-atlas-valuation` owns catalogue import and matched pricing).
- **Pre-data frozen protocol:** commit `56dc27aee65ce9e4ac209b23725bbc213558a4ae`, [`research/permutation-constructor-probes/top3gram-flat-c32/protocol.md`](../../../research/permutation-constructor-probes/top3gram-flat-c32/protocol.md) (SHA-256 `8d98a22b1998bd7c0833f7a0847679237219563548a9c0eff82d46df67d45540`).
- **Implementation:** commit `cabb9538178cc71ebab56f917d6abf265127b295`, [`research/permutation-constructor-probes/top3gram-flat-c32/`](../../../research/permutation-constructor-probes/top3gram-flat-c32/) (`#![forbid(unsafe_code)]`, `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` clean; zero edits to `src/`, root `Cargo.toml`, `frontier/atlas/catalog.json`, or `research/permutation-compression/`). Root baseline `1331a75f`.
- **Raw evidence & SHA-256 manifest:** `research/permutation-constructor-probes/top3gram-flat-c32/data/` (`MANIFEST.sha256`, `environment.txt`, `binaries.sha256`, `exact_{baseline,native}.txt`, `heldout_{baseline,native}.txt`, `heldout_{baseline,native}_repeats.tsv`, `guards_{baseline,native}.txt`, `guards_{baseline,native}_repeats.tsv`, plus retained Run 1 partial-VOID baseline files `*_run1_partial_void.*`).

## 1. Strict C2 Disposition Summary

- **Rule 0 (Exactness & Interval Parity): PASS (100% on both baseline x86-64 and `-C target-cpu=native`).**
- **Rule 1 (Validity & First Online Baseline): PASS (4/4 held-out cells `VALID`, `ctrl_open_fwd_4lane` `C+E` `max/min = 1.0470–1.0834 <= 1.25`).** Establishes the first comparable exact online constructor baseline for `top_3gram_flat_c32_1lane`: best arm **`v2_back_trie_mlp4`** runs in **`749.70–766.94 ms`** constructor time (`C+E = 778.06–796.69 ms`, **`~2.6×` faster** than `#2109`'s `1,960–1,970 ms` offline build) at **`653.0 KiB/blk`** peak scratch and **`36.83 MB`** persistent rep.
- **Rule 2 (`H1`: zero-`FL` / zero-`HashMap` backward trie vs `v0_fl_chase`): PASS (4/4 held-out cells, zero repeat overlap).** Both `v1_back_trie` (`0.6863–0.7087×` `v0`, `652.6 KiB/blk`) and `v2_back_trie_mlp4` (**`0.6500–0.6630×` `v0`**, `653.0` vs `4,032.4 KiB/blk` = **`-83.8%` / `6.18×` lower peak scratch**) clear `<= 0.90×` and strictly lower peak scratch in all four cells with `> 260 ms` disjoint gaps. Adding 4-way singleton MLP (`v2` vs `v1`) cuts `C` by a further `-42` to `-58 ms` (`-5.3%` to `-7.0%`) with zero repeat overlap in 4/4 cells.
- **Rule 3 (`H2`: paid `C + E` vs production `ctrl_open_fwd_4lane`): FAIL (0/4 cells; no paid VM break-even yet).** `v2_back_trie_mlp4` `C+E` is `2.99–3.15×` `ctrl_open_fwd_4lane` (`778–797 ms` vs `247–267 ms`), despite delivering the full `-77` to `-88 ms` (`3.6–4.0×`) consumer speedup (`E = 28.6–30.2 ms` vs `106.0–117.7 ms`). Matched VM break-even requires `C <= ~218–237 ms` (`~3.3×` faster than `v2`).
- **Rule 4 (Guards): PARTIAL / RECORDED GUARD FAILURES.**
  - `guard_random` (`8×100k`, forced Open): post-discovery `m * 200 >= n` rejects `8/8` blocks (`0` Phase-2 work, `0%` transcript blowup), paying `22–24 ms` discovery scan overhead before `ctrl_open_fwd_4lane` fallback.
  - `guard_runs` (`8×200k`): `8/8` blocks pass `open_cap` (`r/n >= 1/64`) and are rejected cleanly by `m * 200 >= n` (`0` Phase-2 work, `0%` transcript blowup), but `~0.73 ms` discovery overhead puts `C` at `+6.5%` to `+8.9%` above `ctrl_open_fwd_4lane` on `VALID` native (`9.24–9.45` vs `8.68 ms`), **failing** the frozen `<= +5%` bar.
  - `guard_text` (`8×40k` synthetic JSON-like BWT): all `8/8` blocks pass both `open_cap` and `m * 200 >= n` (`m/n = 4.4%`) yet yield `U_1/n = 80.99%` (`442 KB > 320 KB`, `C+E = 3.69–6.23` vs `0.88–0.95 ms`), recording that `m/n >= 0.5%` alone does not filter high-`U_1` synthetic text.

## 2. Mechanisms Tested

All three candidate arms take the exact same online `records: &[u16]` MTF run stream as `OpenCells` (`open_core.rs`) and share **Phase 1 (`discover`)**: exact $O(r)$ 2-pass $L$-run top-3-gram interval discovery exploiting lexicographic monotonicity of `(F[x], F[FL[x]], F[FL^2[x]])` (`0` `FL` array, `0` `F_byte` array, `~12 KiB` `two_grams` lengths, mathematically bit-identical to `find_top_kgram_interval(&fl, &f_byte, 3)` on all finite strings).

1. **`v0_fl_chase`:** Builds packed `fl_packed: Vec<u32>` (`(f_byte << 20) | fl_y`, `4*n` B) directly from maximal $L$-runs and chases all `m` anchors forward with a flat open-addressing `WordTable` over `spelling`.
2. **`v1_back_trie`:** Zero `FL` array, zero `HashMap`. Packs each $L$-run into one `u64` (`end | ((dst - pos) & 0xF_FFFF) << 20 | byte << 40`, `8 B/run`), indexed by L2-resident 32-row coarse `bucket_run[x >> 5]`. Exploits the **exact backward-trie dichotomy**: starting from `A = [l3, r3) U {orig_ptr}`, every backward step `LF_c([u, v))` produces one contiguous BWT interval that is either 100% contained in `[l3, r3)` (a provably unique leaf word filling `edges` sequentially) or 100% disjoint from `[l3, r3)`. Width-1 nodes execute a zero-allocation scalar backward loop; `orig_ptr` outside `[l3, r3)` is point-split if encountered and chased as a width-1 root (`+1` word / `+41 B` out of `422,682` words across all `116` blocks).
3. **`v2_back_trie_mlp4`:** Identical Phase 1 and multi-row DFS as `v1_back_trie`, buffering up to `32` independent width-1 singletons into an L1d-hot batch queue + compact suffix arena and draining **4 lanes concurrently** to overlap independent L3 `runs` cache misses.

## 3. Exactness Verification (Mandatory Before Timing)

Both `b13e82d8...` (baseline) and `014f2ae9...` (native) pass `cargo test --release` (`3/3`) and `exact`:
- **Invalid inputs:** `3 / 3` rejected (`n = 0`, `orig_ptr >= n`, record-width mismatch).
- **Exhaustive small permutations (`n = 1..=6`):** `5,039 / 5,039 PASS` (`873` bijections × all `orig_ptr` × 3 arms).
- **Exhaustive binary strings (`n = 1..=6`, self-overlapping 3-grams):** `642 / 642 PASS`.
- **Synthetic BWT & multicycle suite:** `14 / 14 PASS` (`n=1`, `n=2`, constant, periodic `abac`/`aaab`/`aba`/`ab`, `dense_4k`, `run_heavy_4k`, `json_like_bwt`, non-BWT multicycle `64` and `4096`, de Bruijn `B(2,6)`).
- **Guard corpora (forced):** `guard_runs` `8/8`, `guard_text` `8/8`, `guard_random` `8/8 PASS`.
- **Canonical `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`):** **`431 / 431 PASS`** (`233` Open-admitted + `198` forced non-admitted; `0` density-guard declines on admitted blocks). Every block verified for bit-exact `(l3, r3)` vs brute-force reference, exact per-anchor `(next_anchor, word_slice)` edge parity across `v0`/`v1`/`v2`, and byte-identical output vs `mibz2::bwt::walk`.

## 4. Held-Out Comparison Cell (`wikidata[117..233]`, `116` blocks, `104,398,845` B)

- **Machine & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, pinned single-thread (`taskset -c 0`), `7` rotating interleaved repeats, `WARM` and `EVICT64` (`64 MiB` flush).
- **Contention disclosure:** Baseline Run 1 had a single contention spike on `EVICT64` (`ctrl4` spread `1.2807`, `VOID`) and `guard_runs` (`1.3586`, `VOID`); both are preserved verbatim in `data/*_run1_partial_void.*`. Baseline Run 2 on the identical binary (`b13e82d8...`, `loadavg 0.91`) passed `VALID` on both held-out cells (`1.0470` / `1.0480`); native Run 1 (`014f2ae9...`) passed `VALID` on all held-out and guard cells (`1.0296–1.0834`).

### Valid held-out medians (`ms`, `[min..max]`, `wide_blks = 0`, `declined = 0` on all 116 blocks)

| Cell | Arm | `C` ms (`[min..max]`) | `E` ms | `C+E` ms (`[min..max]`) | `C / v0` | `CE / ctrl4` | `disc` | `tbl/fl` | `prop` | `tot_MB` | `pk_KiB` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| base WARM (`1.0470`) | `ctrl_open_fwd_1lane` | 140.78 `[139.01..143.51]` | 117.03 | 257.68 `[254.03..281.08]` | 0.1205 | 1.0236 | 58.95 | 63.60 | 18.61 | 61.53 | 484.4 |
| base WARM | `ctrl_open_fwd_4lane` | 142.08 `[138.85..146.36]` | 107.93 | 251.73 `[241.97..253.34]` | 0.1216 | 1.0000 | 58.06 | 64.73 | 18.65 | 61.53 | 484.4 |
| base WARM | `v0_fl_chase` | 1168.25 `[1087.81..1274.39]` | 34.20 | 1202.44 `[1118.78..1312.03]` | 1.0000 | 4.7766 | 108.29 | 119.75 | 940.05 | 36.83 | 4032.4 |
| base WARM | `v1_back_trie` | 801.78 `[792.07..816.81]` | 30.22 | 832.50 `[820.89..847.02]` | 0.6863 | 3.3071 | 106.85 | 50.02 | 645.11 | 36.83 | 652.6 |
| base WARM | **`v2_back_trie_mlp4`** | **759.39 `[749.28..768.55]`** | **30.16** | **789.26 `[779.44..799.98]`** | **0.6500** | 3.1353 | 107.33 | 50.54 | 600.97 | **36.83** | **653.0** |
| base EVICT64 (`1.0480`) | `ctrl_open_fwd_1lane` | 141.19 `[139.19..144.76]` | 116.37 | 257.64 `[254.79..262.93]` | 0.1249 | 1.0429 | 58.13 | 64.16 | 18.62 | 61.53 | 484.4 |
| base EVICT64 | `ctrl_open_fwd_4lane` | 140.14 `[138.97..144.98]` | 105.96 | 247.05 `[243.09..254.76]` | 0.1239 | 1.0000 | 57.82 | 63.90 | 18.51 | 61.53 | 484.4 |
| base EVICT64 | `v0_fl_chase` | 1130.82 `[1118.58..1263.67]` | 32.56 | 1164.52 `[1150.26..1301.07]` | 1.0000 | 4.7137 | 107.20 | 118.24 | 905.98 | 36.83 | 4032.4 |
| base EVICT64 | `v1_back_trie` | 791.51 `[783.31..804.58]` | 29.09 | 820.60 `[810.35..835.28]` | 0.6999 | 3.3216 | 104.88 | 49.78 | 637.02 | 36.83 | 652.6 |
| base EVICT64 | **`v2_back_trie_mlp4`** | **749.70 `[741.71..758.09]`** | **28.65** | **778.06 `[769.26..788.33]`** | **0.6630** | 3.1494 | 105.98 | 49.79 | 593.02 | **36.83** | **653.0** |
| nat WARM (`1.0765`) | `ctrl_open_fwd_1lane` | 146.60 `[144.55..153.83]` | 124.39 | 270.01 `[267.02..297.34]` | 0.1260 | 1.0324 | 63.91 | 64.30 | 17.87 | 61.53 | 484.4 |
| nat WARM | `ctrl_open_fwd_4lane` | 146.12 `[143.90..153.09]` | 115.42 | 261.54 `[255.61..275.17]` | 0.1256 | 1.0000 | 63.59 | 64.88 | 17.52 | 61.53 | 484.4 |
| nat WARM | `v0_fl_chase` | 1163.67 `[1046.64..1308.43]` | 32.34 | 1196.01 `[1075.08..1344.69]` | 1.0000 | 4.5729 | 107.50 | 119.11 | 935.23 | 36.83 | 4032.4 |
| nat WARM | `v1_back_trie` | 804.88 `[798.67..840.41]` | 28.52 | 833.08 `[826.76..871.61]` | 0.6917 | 3.1853 | 106.15 | 39.53 | 659.77 | 36.83 | 652.6 |
| nat WARM | **`v2_back_trie_mlp4`** | **758.42 `[755.30..784.68]`** | **28.57** | **786.83 `[782.21..815.26]`** | **0.6517** | 3.0084 | 106.61 | 39.66 | 612.78 | **36.83** | **653.0** |
| nat EVICT64 (`1.0834`) | `ctrl_open_fwd_1lane` | 150.88 `[144.19..201.19]` | 130.53 | 280.32 `[261.56..374.29]` | 0.1296 | 1.0515 | 66.15 | 65.92 | 18.01 | 61.53 | 484.4 |
| nat EVICT64 | `ctrl_open_fwd_4lane` | 147.87 `[145.00..158.54]` | 117.66 | 266.58 `[258.51..280.07]` | 0.1270 | 1.0000 | 64.62 | 65.90 | 18.07 | 61.53 | 484.4 |
| nat EVICT64 | `v0_fl_chase` | 1164.11 `[1073.61..1204.35]` | 31.95 | 1196.06 `[1103.19..1238.03]` | 1.0000 | 4.4867 | 107.35 | 115.92 | 940.20 | 36.83 | 4032.4 |
| nat EVICT64 | `v1_back_trie` | 825.03 `[805.04..849.02]` | 28.73 | 854.12 `[832.52..880.86]` | 0.7087 | 3.2040 | 110.81 | 40.19 | 676.04 | 36.83 | 652.6 |
| nat EVICT64 | **`v2_back_trie_mlp4`** | **766.94 `[759.53..794.72]`** | **29.79** | **796.69 `[786.47..826.17]`** | **0.6588** | 2.9886 | 107.03 | 40.03 | 620.58 | **36.83** | **653.0** |

*(`ctrl_open_*` `disc/tbl/prop` columns hold `a6a/a6b/wire`; `pad <= 0.02 ms` across all arms. Structural product counts on all 116 blocks: `2,832,044` visits, `U_1/n = 16.97%` (`17.72 MB`), `struct_B = 11,328,176`; `v0` `dict_B = 25,498,728` / `|V| = 422,682`, `v1`/`v2` `dict_B = 25,498,769` / `|V| = 422,683`.)*

## 5. Guard Corpora (`5` WARM repeats)

- **`guard_runs` (`8 × 200k`):** `8/8` declined by `m * 200 >= n` (`0` Phase-2 work, `0%` transcript blowup, falls back to `ctrl_open_fwd_4lane`), but `~0.73 ms` discovery scan raises `C` from `8.68 -> 9.24–9.45 ms` (`+6.5%` to `+8.9%`) on `VALID` native (`spread 1.0747`), failing the `<= +5%` guard bar. Baseline `guard_runs` had one `11.28 ms` control spike (`spread 1.2828`, `VOID`, `8.66 -> 9.15–9.25 ms`).
- **`guard_text` (`8 × 40k` synthetic JSON-like BWT, `VALID` both builds `1.0754`/`1.0991`):** `0/8` declined (`m/n = 4.4%`), yielding `U_1/n = 80.99%` (`442 KB > 320 KB`), `C = 3.62–6.24 ms` vs `ctrl4 0.51–0.57 ms` (`E = 0.06` vs `0.37 ms`).
- **`guard_random` (`8 × 100k`, forced Open, `VALID` both builds `1.0296`/`1.0768`):** `8/8` declined by `m * 200 >= n` (`0` Phase-2 work, `0%` transcript blowup, `C = 35.15–37.29 ms` vs `ctrl4 12.98–14.77 ms` due to `22–24 ms` discovery scan).

## 6. Root-Cause Phase Ledger & Next Distinct Levers

The zero-`FL`, zero-`HashMap` backward-$\text{LF}$ trie cut singleton chasing down to **`12,029,872` steps** (`11.5%` of `n = 104.4M` — an **`8.7×` step reduction**!) and cut peak scratch **`6.18×`** (`4,032 -> 653 KiB/blk`). The remaining `750–767 ms` in `v2_back_trie_mlp4` decomposes sharply:
1. **`prop` (`593–621 ms`, `79–81%` of `C`) is dominated by `2,915,453` multi-row internal trie nodes (`~25,133`/blk), NOT singletons:** 4-way MLP shaved `44–55 ms` off the `12.03M` singleton steps (implying singletons cost `~100–150 ms`), leaving `~450–500 ms` (`~160 ns/node`) in the `2.92M` multi-row DFS nodes executing `byte_head[256]` / `child_nodes` / `seg_pool` bookkeeping on tiny width-`2..8` nodes. **Next lever #1:** inline narrow-node (`width <= 4..8`) handling without `byte_head`/`seg_pool` allocation (or routing width-`2..4` directly into batched MLP), and/or fusing `A6b`-style thick-run skipping into backward propagation.
2. **`discover` (`106–108 ms`, `14%` of `C`) + `table` (`40–50 ms`, `5–7%` of `C`):** Currently three passes over `records`/`run_pos`/`run_byte` plus a fourth pass to pack `runs` + `bucket_run`. **Next lever #2:** fuse `maximal` + Pass 1b, prune Pass 1c buckets whose `counts[c1] <= best_len` (branch-and-bound, also slashing `guard_runs`/`guard_random` discovery cost below `+5%`), and fuse `runs` + `bucket_run` packing directly into Pass 1c (eliminating the `40–50 ms` `table` pass).
3. **Honest caveats:** Standalone 2-vCPU Haswell VM online constructor receipt only; unpriced (`catalog.json` untouched), not an i9-10900K measurement, not a decoder adoption claim, and `H2` (paid break-even) and `guard_runs` `+5%` overhead bar are currently FAIL. All prior `BandBipartite` (`v1`–`v9`) and `#992`/`#1013`/`#1038` STOPs remain unchanged.
