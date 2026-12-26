# Frozen Whole-Call Forecasts, Uncertainty & Overlap Matrix

**Pre-i9 forecast** — no i9 run dispatched or claimed. Calibrated exclusively against observed i9-10900K anchors from `#4114` (PR `#4104` A2 readback, master `a60552ac`, v0.5.38) and `claude/loving-goodall-dg1hv3` (`43e0349ead53f76b89cb086f972a6d9df4053e3e`: `TRAFFIC.md`, `replay/README.md`, `data/stage-pools-v2.txt`).

## 1. Calibration Anchors (i9-10900K, v0.5.38 / `a60552ac`)
- `decode_parallel`, 10 unrestricted threads, fresh output:
  - Wikidata x4 (932 Open blocks): **127.09 ms** (`125.77 ms` v0.5.38 release), DRAM traffic **1.414 GB R + 1.840 GB W = 3.254 GB**.
  - Wikidata x1 (233 Open blocks): **36.46 ms**.
  - 3,532 distinct blocks: **631.2 ms**.
  - Text: **65.54 ms**.
- Effective all-core clock: **4.89 GHz** (`48.9M` core-cycles across 10 workers per `1 ms` wall).
- Measured i9 line prices (`TRAFFIC.md`, A2 less base):
  - Extra DRAM read (chase order vs L3 hit): **22 [10, 33] cycles/line**.
  - No-read fill (`rep stosb` > 2,048 B): **13 [6, 21] cycles/line**.
- Shared-L3-cliff exchange rate (`replay/README.md`, 20 MiB L3, random-victim replay matched i9 1.414 GB reads): **~630 refetched lines/block per 64 KiB less live scratch per worker**.
- Live `Program` count per worker (`data/stage-pools-v2.txt`, 10T, real file incl. short blocks):
  - Steady / low: **1.05 prog/worker**
  - Real file order (14.2 mean, 21 max): **1.42 prog/worker**
  - Shuffled (17.5–19.1 mean, 38–41 max): **1.91 prog/worker**

> Note: A2 (`#4114`) proved a static 2 MiB/worker partition misses cross-worker eviction jumps (`+160 MB` reads on x4). All forecasts therefore separate: (a) deterministic CPU + 2 MiB-LL direct-line deltas from Callgrind, and (b) shared-L3-cliff refetch savings using the calibrated `replay/README.md` exchange rate across `1.05 / 1.42 / 1.91` live programs/worker.

## 2. Surviving Candidate #1: `D5a` Zero-Copy + Fixed-16 Store (`d5a_zerocopy.patch`)

Live dictionary delta per Open block:
- **Wikidata (233 Open):** `63.40 -> 47.88 KiB` (**`-15.52 KiB/blk`, `-24.5%`**, `-177.2` live read lines; smaller on **233/233** blocks, range `-6.65` to `-30.71 KiB`).
- **`c00` distinct (342 Open):** `71.44 -> 45.43 KiB` (**`-26.00 KiB/blk`, `-36.4%`**, `-346.7` live read lines; smaller on **342/342** blocks, range `-15.80` to `-38.86 KiB`).

### 2a. Wikidata x4 (932 Open blocks, baseline `127.09 ms`, `3.254 GB` DRAM traffic)

| Component | Basis | DRAM traffic delta (x4) | Wall delta `[lo, mid, hi]` (ms) |
| --- | --- | ---: | ---: |
| Direct CPU + 2 MiB-LL (`whole-call TOTAL`) | `e2e_wikidata_d5z2 - base` (`×4`): `Ir +51.3M`, `D1mr -2.12M`, `D1mw +20k`, `DLmr -9.8k`, `DLmw -303.9k`, `Bcm -525k` | `-0.63 MB R`, **`-19.45 MB W`** | **`[-0.15, -0.10, -0.06]`** |
| *(Reference: 4 touched fns only)* | `spell_d5_avx2` + `induced` + `capture` + `edited_length_d5` (`×4`): `Ir -12.7M`, `D1mr -2.99M`, `D1mw -333k`, `DLmr -30.5k`, `DLmw -430.2k`, `Bcm -662k` | *(`-1.95 MB R`, `-27.53 MB W`)* | *(`[-0.66, -0.59, -0.52]`)* |
| L3-cliff refetch (`1.05` prog/worker) | `-16.3 KiB/worker` -> `-160 lines/blk` | `-9.6 MB R` | `[-0.10, -0.07, -0.03]` |
| L3-cliff refetch (`1.42` prog/worker) | `-22.0 KiB/worker` -> `-217 lines/blk` | `-12.9 MB R` | `[-0.14, -0.09, -0.04]` |
| L3-cliff refetch (`1.91` prog/worker) | `-29.6 KiB/worker` -> `-292 lines/blk` | `-17.4 MB R` | `[-0.18, -0.12, -0.06]` |
| **Combined (conservative `TOTAL` + L3-cliff)** | `1.05–1.91 prog/worker`, `10–33 cyc/read`, `6–21 cyc/write` | **`-29.7 to -37.5 MB` (-0.9% to -1.2%)** | **`[-0.33, -0.19, -0.09] ms` (`-0.15%`)** |
| **Combined (4-fn scope + L3-cliff)** | Same, excluding unrelated layout/libc drift outside touched fns | **`-39.1 to -46.9 MB` (-1.2% to -1.4%)** | **`[-0.84, -0.68, -0.55] ms` (`-0.54%`)** |

**Caveat on `Kernel` RSS:** In the research patch (`d5a_zerocopy.patch`), `Kernel` retains `inline16`/`lens`/`spelling` for fallback routes alongside `d5_offs`/`d5_pool` for `Program` (whereas `Program` drops `slots`/`widths`/`long` completely). On a production port, unifying or lazily sizing `d5_offs`/`d5_pool` removes that duplicate worker-local high-water mark. Note also that `D5a` leaves `Buffer.pre` and `rep stosb` fill completely untouched (**0 A2 regression risk**).

### 2b. Distinct Blocks (3,532 blocks, baseline `631.2 ms`; scaled `8.101×` from `c00` 436 blocks / 342 Open)

| Component | Basis | DRAM traffic delta (3,532) | Wall delta `[lo, mid, hi]` (ms) |
| --- | --- | ---: | ---: |
| Direct CPU + 2 MiB-LL (`whole-call TOTAL`) | `e2e_c00_d5z2 - base` (`×8.101`): `D1mr -10.34M`, `D1mw -44k`, `DLmr -1.04M`, `DLmw -725k`, `Bcm -843k`, `Ir +236M` | **`-66.46 MB R`, `-46.39 MB W`** (**`-112.85 MB`**) | **`[-0.68, -0.33, +0.03]`** |
| *(Reference: 4 touched fns only)* | `spell_d5_avx2` (`-3.7M U`) + `induced` (`-4.8M U`) + `capture` (`-1.5M U`) = `-10.0M U` (`×8.101 = -81.0M U`) | *(`-66.4 MB R`, `-67.4 MB W`)* | *(`~ -1.66 ms`)* |
| L3-cliff refetch (additional, cold/shuffled) | `-26.00 KiB/blk` × `1.05–1.91` prog/worker | *(partially overlaps `DLmr -66.5 MB` above — do NOT double-count!)* | `[-0.35, -0.20, -0.05]` incremental |

> **Important:** On cold distinct blocks, `c00` at `LL=2 MiB` already sees `-128.2k DLmr` (`-66.5 MB` scaled). The shared-L3-cliff term is **not** fully additive with `DLmr`; only count the marginal eviction saving beyond `LL=2 MiB` when projecting i9 distinct wall time.

### 2c. Guard Corpora (`text`, `random`, `records`, `runs`, `pattern`)
None of the 5 guard corpora enter `Program` (`text`/`records`/`runs` -> `fallback_runs`, `random` -> `fallback_mtf`, `pattern` -> `settled`). Expected delta: **`0.00%`** (noise-only, byte-exact verified).

### 2d. Decision Bar for Any Future i9 Test of `D5a`
Because the conservative whole-call Wikidata x4 point estimate is **`-0.19 ms` (`-0.15%`, range `-0.09` to `-0.33 ms`)** and the 4-fn estimate is **`-0.68 ms` (`-0.54%`)**, `D5a` alone is likely **small** on Wikidata x4 (though stronger on cold distinct corpora, `-113 MB` traffic and `-0.3` to `-1.7 ms`) and is best **evaluated alongside** or **stacked on top of** the shared frame pool / `b2v9` rather than burning a dedicated i9 slot in isolation unless paired with another dictionary/capture improvement.

## 3. Surviving Candidate #2 (Deferred): `S1` (`Strip8`, 12 B -> 8 B strips)
- Census-only exact fit: **100.00%** on 233/233 Wikidata Open blocks and 342/342 `c00` Open blocks (`max_f=899,983 < 2^20`, `max_t=15,171 < 2^18`, `max_w=32,050 < 2^18`).
- Footprint delta: **`-12.65 KiB/blk`** (`wk`), **`-12.45 KiB/blk`** (`c00`), `Plan`-only (`ranks.strips` is dead before `Finish`).
- Net ceiling (Wikidata x4): `saved = 1.6M` (hi `3.0M`) vs est `cost = 0.5M` cyc/233 -> **`+1.1M` cyc/233 (`~ -0.09 ms` x4, `-0.07%`)**.
- **Deferred** because it overlaps `b2v9` (PR `#4106`) directly inside strip construction (`src/open/endpoint/out_scratch_flat/retained.rs`, `src/open.rs`).

## 4. Overlap Matrix

| Candidate | Shared frame pool / `stage-pools-v2` (`claude/loving-goodall-dg1hv3`) | `b2v9` (PR `#4106`) | A2 (`#4114`) |
| --- | --- | --- | --- |
| **`D5a` zero-copy** | **0% algorithmic overlap, 0% file overlap.** Frame pool / stage pools target `Buffer.pre` page tape, `outq`, and `edges` arenas; neither touches `Program` dictionary (`slots`/`widths`/`long` -> `offs`/`pool`). **Fully additive.** | **0% algorithmic overlap; minor textual merge touch** in `src/open/out_scratch_flat.rs`, `src/open/interval_rle.rs`, `src/open/out_tail_tour/program.rs`, `src/open.rs` (both read/modify different fields — `b2v9` replaces strip construction, `D5a` replaces dictionary storage). **Fully additive.** | **0% overlap / 0 risk.** Leaves `Buffer.pre` and `rep stosb` fill untouched. |
| **`S1` (`Strip8`)** | **0% overlap** (strips are `Plan`-only, not pooled frames). | **Direct overlap** in `retained.rs` / `open.rs` strip builder; wait for `b2v9` decision first. | **0% overlap.** |

## 5. Joint Ranking (Orthogonal Active-Scratch Survivors)
1. **`D5a` zero-copy + fixed-16 store** — `-15.52 KiB/blk` (`wk`), `-26.00 KiB/blk` (`c00`); **0%** algorithmic overlap with frame pool & `b2v9`; beats `base` on `U`, `D1mr`, `DLmr`, `DLmw`, and `Bcm` on both `wikidata` and `c00`; exact prototype preserved in `d5a_zerocopy.patch`.
2. **`S1` (`Strip8`)** — `-12.65 KiB/blk` (`Plan`-only, `~ -0.09 ms` x4); deferred due to direct overlap with PR `#4106` (`b2v9`).
3. **All other 14 candidates (`T1_32`, `T1_16`, `T2_32`, `T3`, `T4`, `T5`/`T6`, `D1` standalone, `D2`, `D5_bl`, `D5a` capture-conv, `D6`, `D3`/`D4`/`D7`/`D8`/`D9`, `S4`, `S5`, `S2`/`S3`/`S6`/`S7`)** — **STOP / EXCLUDED / PRIOR STOP.**
