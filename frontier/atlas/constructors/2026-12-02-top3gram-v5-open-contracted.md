# Constructor Receipt: Two-Stage `Open(L)`-Contracted First-Return Construction for `top_3gram_flat_c32_1lane` (`v5a`–`v5e`)

- **Date:** 2026-12-02
- **Claim:** `permutation-constructor-golf--open-contracted-top3gram` (programme `permutation-constructor-golf`, mechanism `open-strip-contracted-trigram-induction`)
- **Target product:** `top_3gram_flat_c32_1lane` (prebuilt witness [`2026-12-01-kgram-flat-frontier.md`](../products/2026-12-01-kgram-flat-frontier.md); prior online records [`2026-12-01-top3gram-flat-c32-online-baseline.md`](2026-12-01-top3gram-flat-c32-online-baseline.md) `v2_back_trie_mlp4` and [`2026-12-02-top3gram-v4-endpoint-induction.md`](2026-12-02-top3gram-v4-endpoint-induction.md) `v4d_endpoint_direct7`).
- **Kind:** `online` (unpriced standalone constructor receipt; zero edits to `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, `research/permutation-compression/`, or `frontier/atlas/catalog.json`).
- **Pre-data frozen protocol:** commit `96257912c40f66a0c729644b1fe9664c648ee2cb`, [`research/permutation-constructor-probes/open-contracted-top3gram/protocol.md`](../../../research/permutation-constructor-probes/open-contracted-top3gram/protocol.md) (`SHA-256 = da0b927727fdb10eda54af99492b4620a7bf99e9df36faf0464c94c049c7c572`).
- **Frozen Stage 3 implementation:** commit `a2338e00fde8c5a2440ca3eed8a7d5506ff2fd2c` (root base `f9113c954811e66c2ed2142f51a298cb6a5c780b`), `#![forbid(unsafe_code)]`, `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` clean.
  - Baseline x86-64 binary SHA-256: `87e0396c3dc9a25a8ddff2d4ee0ebe5d9ad59e41ec83c11e495561fd71d27e05`
  - Native (`-C target-cpu=native`) binary SHA-256: `296859b0fbf958114fc19e42843882ac58f4eb6ee4d94b03d2ba3dcdcdf5276d`
- **Canonical corpus & raw manifest:** `wikidata.bz2` (`SHA-256 = 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`); raw TSVs, exactness logs, Callgrind cache-sim logs, and `MANIFEST.sha256` in [`research/permutation-constructor-probes/open-contracted-top3gram/data/`](../../../research/permutation-constructor-probes/open-contracted-top3gram/data/MANIFEST.sha256).

## 1. Strict Frozen Disposition Summary

- **Rule 0 (Exactness & Safety): PASS (100% on both frozen binaries).**
  - `3/3` malformed inputs rejected (`n=0`, `p>=n`, record-sum mismatch) across all 11 arms.
  - `5,039/5,039` exhaustive ($n = 1 \dots 6$), `642/642` binary ($n = 1 \dots 6$), `14/14` synthetic/multicycle/periodic, `24/24` guard blocks, and **`431/431` canonical Wikidata blocks** (`233` admitted + `198` forced non-admitted, `0` declined on admitted) pass per-anchor `(next_anchor, word_slice)` exact parity against `v0_fl_chase` and byte-identical replay via `consume_flat_c32_1lane` against `mibz2::bwt::walk`.
  - Held-out persistent representation: `36,826,904` B, `422,682` unique words, `U_1/n = 16.97%` (`17,720,928` B) — byte-exact match to `v0_fl_chase` and `v4d_endpoint_direct7`.
- **Rule A (Conjunctive 3-Part Gate vs `v4d_endpoint_direct7`): STRICT PARTIAL (Wall & Scratch PASS decisively; `Ir` clause strictly MISSES `<= 0.80x` at `0.8732x` while 256 KiB L2 misses drop `-54.95%`).**
  - **Wall-clock clause (`C <= 0.80x v4d`, zero overlap):** **PASS on the `1/1 VALID` held-out cell (`heldout_nat_warm`, `ctrl4 spread = 1.0767 <= 1.25`):** `v5e_dir12` measures `C = 2,292.11 [2,227.18..2,324.17] ms` vs `v4d` `3,146.75 [3,077.10..3,276.54] ms` — **`0.7284x v4d` (`-27.16%`, ZERO OVERLAP, `752.9 ms` disjoint gap!)** and **`0.5498x v2` (`-45.02%`)**, cutting `C+E / ctrl4` from `2.9241x` (`v2`) and `2.2020x` (`v4d`) down to **`1.6181x`**. The other 3 held-out wall cells (`heldout_nat_evict64` `1.6983`, `heldout_base_warm_run1_void` `1.2760`, `heldout_base_evict64_run1_void` `1.3003`) are strictly reported as **`UNRESOLVED (VOID)`** under shared 2-vCPU VM load (`loadavg 8.13–8.33`); their raw medians show the same `-24.2%` to `-32.9%` gain (`0.6715x–0.7580x v4d`, with `heldout_nat_evict64` also zero overlap `2,577.27 < 2,912.41`).
  - **Scratch clause (`< 0.60x v4d`):** **PASS** — `v5e_dir12` uses **`970.9 KiB/blk` avg / `1,237.6 KiB` max** live length-based scratch vs `v4d`'s `2,439.7 KiB/blk` avg / `6,707.7 KiB` max (**`0.3979x` avg, `-60.2%`; `0.1845x` max, `5.42x` lower peak**).
  - **Instruction clause (`Ir <= 0.80x v4d`):** **STRICT MISS (`0.8732x v4d`)** on deterministic Callgrind (`2,718.5M` vs `3,113.4M Ir`, `-12.68%`). Simulated i9-10900K cache counts (`32 KiB 8-way L1d`, `256 KiB 4-way L2`) explain why `-12.68% Ir` converts to **`-27.2%` real wall speedup**: `v5e_dir12` cuts **32 KiB L1d misses by `-42.64%` (`32.21M -> 18.47M`)** and **256 KiB L2 misses by `-54.95%` (`21.72M -> 9.79M`, `2.22x` fewer L2 misses!)**.
- **Rule B (Paid Break-Even `C+E <= 0.95x ctrl_open_fwd_4lane`): FAIL (`1.6181x ctrl4` on VALID `heldout_nat_warm`).** Closes over half the remaining gap from `v4d` (`2.202x -> 1.618x`) while preserving `top_3gram_flat_c32_1lane`'s `5.54x` consumer speedup (`E = 108.9` vs `602.7 ms`).
- **Rule C (Guards):**
  - `guard_random` (`8 x 100k`, `VALID` in 2/2 builds: `1.0534` base, `1.2177` nat): **PASS** (`8/8` declined, `0` Phase-2 work, `0.9973x ctrl4` base / `0.9837x ctrl4` native, both `<= 1.15x`).
  - `guard_runs` (`8 x 200k`): `8/8` declined, `0` Phase-2 work, `disc = 0.27 ms` base / `0.45 ms` nat (matching `ctrl4` `0.27 / 0.44 ms`); baseline (`VALID 1.2397`) fallback `ctrl4` experienced host contention (`41.57` vs `33.66 ms`, `CE/ctrl4 = 1.3498` **FAIL** on this contended cell, though faster than `v4d` `46.04 ms` zero-overlap); native (`VOID 1.4816`) raw `0.9978x ctrl4`.
  - `guard_text` (`8 x 40k`, synthetic JSON-like BWT): recorded guard failure preserved (`0/8` declined, `U_1/n = 80.99%`, `442 KB > 320 KB`; both builds `VOID` from 4 ms scheduler preemptions on the `<1 ms` control; raw `v5e_dir12` cuts `C` `-8.4%..-48.9%` and scratch `3.76x` vs `v4d`: `84.7` vs `318.5 KiB/blk`).

## 2. Mechanism & Dev-Split Variant Progression (`wikidata[0..117]`, `105.3 MB`)

By exact nested first-return transitivity, retaining `A = [l3, r3) U {orig_ptr}` inside `Open(L)` (`A subseteq V_1`, splitting thick strips at `{l3, r3, orig_ptr}`) maps `[l3, r3)` to a single contiguous rank interval `[a_lo, a_lo + (r3 - l3))` in `0..m_1` (`m_1/n = 12.3%–15.0%` at `L = 8..16`). Every anchor chase on `edges[0..m_1]` visits each `V_1` row at most once (`<= m_1` total steps), keeping Stage A's endpoint linked list inside L2 (`~3,821` thick strips/blk at `L=12` vs `v4d`'s `65k` runs / `1.56 MiB` `NarrowNode` array).

Dev-split ablation findings (`train`, `117` blocks, `105.3 MB`):
1. **`v5a_open16_chase1` (`2,946.7M Ir`, `1,064.6 KiB` avg scratch):** Sequential 1-lane chase with 1-hop direct `code_to_wid[c0]` (`60.9%` of anchors at `L=16`, `99.3%` hit rate) + zero-double-copy `PackedWordTable` already beat `v4d` (`3,142.6M Ir`, `-6.2% Ir`, `-21.9%` wall).
2. **`v5b` / `v5c` / `v5d` (8-lane `Vec` / 2-pass `pending` + 4-lane `StackLane` MLP, falsified on dev):** Multi-lane buffering regressed wall time (`+12%..+20%` vs `v5a`) and added `Ir` (`3,316.6M` vs `2,946.7M`) because `61–68%` of anchors finish in 1 hop directly from contiguous `core.edges[a_lo..a_lo+a_len]`, so `pending`/lane-scheduling overhead exceeded MLP latency savings on the `~560 KiB` `edges` array.
3. **`v5e_dir12` (selected for Stage 3 confirmation):** Combines fused `(run_pos, run_byte)` Stage A + compact guarded 240/256 OutQ + unpacked SoA `Narrow` endpoint IET (`L = 12`, `m_1/n = 13.89%`, `63.8%` 1-hop / `11.0%` 2-hop with `99.2%` / `96.3%` memo hits) + single-loop sequential 1-hop / L1-hot 1024-slot 2-hop memo + fixed-16B `copy_from_slice` spelling cursor into pre-sized `out_map.spelling` (`intern_range`, saving `-140M Ir` vs `Vec::extend_from_slice`). Hit dev minimum **`2,660.6M Ir`** (`0.8466x v4d`, `0.5955x v2`) at `946.2 KiB/blk` avg scratch.

## 3. Held-Out Confirmation Evidence (`wikidata[117..233]`, `116` blocks, `104,398,845` B)

### 3a. Deterministic Callgrind `Ir` & Simulated i9-10900K Cache Misses (`callgrind_heldout_l2_256k.tsv`)

Baseline x86-64 frozen binary `87e0396c...`, `--I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64`, `--toggle-collect='*single_timed_loop*'`, construction (`C`) only:

| Arm | `Ir` (`C`) | `Ir / v4d` | `D1` misses (32 KiB) | `D1 / v4d` | `LLd` misses (256 KiB L2) | `L2 / v4d` | `pk_avg / pk_max` (KiB) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_open_fwd_4lane` | 855,884,164 | 0.2749x | 5,675,057 | 0.1762x | 2,860,438 | 0.1317x | 750.7 / 844.7 |
| `v4d_endpoint_direct7` | 3,113,392,029 | 1.0000x | 32,207,332 | 1.0000x | 21,723,545 | 1.0000x | 2,439.7 / 6,707.7 |
| **`v5e_dir12`** | **2,718,516,223** | **0.8732x** | **18,472,731** | **0.5736x** | **9,785,673** | **0.4505x** | **970.9 / 1,237.6** |

### 3b. Paired Rotating Wall-Clock Confirmation (`n = 7`, pinned `taskset -c 0`, 2-vCPU Xeon @ 2.30 GHz)

| Cell (`ctrl4` spread) | Arm | `C` med ms (`[min..max]`) | `E` med ms | `C+E` med ms | `C / v4d` | `zo_v4d` | `C / v2` | `CE / ctrl4` | `pk_avg / max` (KiB) |
|---|---|---:|---:|---:|---:|:---:|---:|---:|---:|
| **nat WARM (`1.0767` VALID)** | `ctrl_open_fwd_4lane` | 906.95 `[780.84..931.99]` | 602.73 | 1480.88 | 0.2882 | True | 0.2176 | 1.0000 | 826.9 / 851.0 |
| nat WARM (VALID) | `v2_back_trie_mlp4` | 4168.84 `[4084.08..6010.46]` | 198.08 | 4330.30 | 1.3248 | False | 1.0000 | 2.9241 | 653.0 / 1628.8 |
| nat WARM (VALID) | `v4d_endpoint_direct7` | 3146.75 `[3077.10..3276.54]` | 93.60 | 3260.87 | 1.0000 | — | 0.7548 | 2.2020 | 2439.7 / 6707.7 |
| nat WARM (VALID) | `v5a_open16_chase1` | 2679.51 `[2526.76..2876.29]` | 172.37 | 2804.66 | 0.8515 | True | 0.6427 | 1.8939 | 1082.7 / 1458.8 |
| **nat WARM (VALID)** | **`v5e_dir12`** | **2292.11 `[2227.18..2324.17]`** | **108.86** | **2396.23** | **0.7284** | **True** | **0.5498** | **1.6181** | **970.9 / 1237.6** |
| nat EVICT64 (`1.6983` VOID) | `v4d_endpoint_direct7` | 3492.96 `[2912.41..3705.52]` | 149.11 | 3662.34 | 1.0000 | — | 0.8095 | 2.3007 | 2439.7 / 6707.7 |
| nat EVICT64 (VOID) | `v5e_dir12` | 2345.49 `[1949.13..2577.27]` | 160.19 | 2578.57 | 0.6715 | True | 0.5436 | 1.6199 | 970.9 / 1237.6 |
| base WARM (`1.2760` VOID) | `v4d_endpoint_direct7` | 2551.84 `[1901.22..2911.05]` | 72.79 | 2615.51 | 1.0000 | — | 0.7688 | 2.2646 | 2439.7 / 6707.7 |
| base WARM (VOID) | `v5e_dir12` | 1934.22 `[1425.91..1974.37]` | 124.53 | 2042.09 | 0.7580 | False | 0.5827 | 1.7681 | 970.9 / 1237.6 |
| base EVICT64 (`1.3003` VOID) | `v4d_endpoint_direct7` | 3362.07 `[2602.29..3905.36]` | 134.72 | 3560.23 | 1.0000 | — | 0.8144 | 2.4218 | 2439.7 / 6707.7 |
| base EVICT64 (VOID) | `v5e_dir12` | 2476.93 `[1947.34..2644.82]` | 119.01 | 2617.44 | 0.7367 | False | 0.6000 | 1.7805 | 970.9 / 1237.6 |

## 4. Residual Phase Ledger & Next Distinct Levers

On `heldout_nat_warm` (`v5e_dir12` `C = 2,292 ms` vs `ctrl4 C+E = 1,481 ms`, `E_3gram = 109 ms`):
1. **`disc` (`275 ms`, `12.0%`):** Branch-and-bound top-3-gram discovery over `65k` runs.
2. **Stage A `Open(12)` (`843 ms`, `36.8%`):** Comparable to `ctrl4`'s `Open(16)` `C = 907 ms`.
3. **Stage B contracted chase + `PackedWordTable` (`1,179 ms`, `51.4%`):** `14.6M` hops on `m_1`, of which `63.8%` are 1-hop (`99.2%` cached) and `11.0%` are 2-hop (`96.3%` cached); the remaining `25.1%` (`>= 3`-hop anchors) still spell and hash `~60+ MB` of duplicate candidate bytes in `PackedWordTable`. **Next distinct lever:** exact **band/interval coalescing** on the `25%` multi-hop anchors (avoiding re-chasing and re-hashing consecutive anchors in the same `Open` band, targeting `-400..600 ms` toward paid break-even `<= 1.0x ctrl4`) or **band-native / selective partial contraction** skipping full `FlatSpanMap` spelling materialisation.
4. **Honest caveats:** Standalone 2-vCPU Haswell VM online constructor receipt only (unpriced, not i9-10900K or production adoption); 3/4 held-out wall cells `VOID` under shared-VM `loadavg 8.1–8.3` (quiet-host rerun of frozen binaries `87e0396c` / `296859b0` would close them); Rule A `Ir` clause strictly missed (`0.8732x` vs `<= 0.80x`) and Rule B (`<= 0.95x ctrl4`) failed (`1.618x`).
