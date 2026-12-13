# Protocol: Width-Bucketed Action-Class Split-Flat (`WB_Flat`) and Zero-Tape Unpermuted AVX2-RLE Phase Split (`UPW`)

- **Investigation:** `decoder-composition--unpermuted-action-phase-split`
- **Mechanism:** `width-bucketed-action-flat-and-unpermuted-avx2-rle-phase-split`
- **Base `origin/master`:** `ece864ec` (frozen before experiments)
- **Repository `src/` edits:** `0` (all variants compile as isolated scratch overlays under `target/unpermuted-action-flat/`, `#![forbid(unsafe_code)]` for all new modules, reusing existing audited crate-internal `crate::rle` and `crate::crc`).

## 1. Research Questions & Hypotheses

PRs #3070 and #3072 established that immediate flat spelling (`Flat`) and 96-anchor absorbing-sentinel touring (`Tour`) exhibit super-additive complementarity (`FT/U = 0.929–0.966` CPU), while PR #3072 F1 showed standalone `Flat` fails on stock 4-lane `lanes::walk` (`+16.2%` walk regression from `inline16` growing to `62.3 KiB` and `spelling` to `313 KiB`), PR #3073 showed `LONG` `Dictionary::contents` (`43.5 KiB` L2-resident `spelling`) is cache-load-bearing and bounded-slab `QD_8` with `8×4 KiB` slabs + full-block permutation/shift trails stock `C` (`1.010x`), and Seat D's physical intervention (`2026-12-12-1607-physical-issue.md`) showed `Tour`'s `2.22 MB/worker` tape inflates DRAM traffic and leaves `BzReader` serial-scanner bound at 8 workers.

This investigation tests four frozen hypotheses:

1. **H1 — Standalone `Flat` Rescue via Width-Bucketed Shared-Base Action Tables (`WB_L` vs `C`/`U`):**
   Replacing `Flat`'s `512 KiB` mixed tape and `16+1 B` uniform `inline16+lens` table with:
   - register-packed `u32` immediate (`len <= 3`) and `u128` short scratch (`len = 4..=15`) during elimination (zero short-word writes to `spelling`),
   - shared-base (`W + c`) stack-hash (`[u32; 512]`) LONG-only deduplication keeping `spelling` L2-resident (`<= 70 KiB` live), and
   - contiguous width-bucketed constant-advance action classes (`0..256` 0B literal, `act2` 2B, `act4` 4B branchless 3/4B, `act8` 8B 5..7B, `act16` 16B 8..15B, `act_long` 8B, **zero `lens[]` array**, `~10–13 KiB` total L1d footprint)
   eliminates standalone `Flat`'s `+16.2%` walk penalty on stock 4-lane `lanes::walk` (`WB_L/C <= 0.975` process CPU on `seq` and `<= 1.02x` RSS).

2. **H2 — Zero-Tape Unpermuted Phase-Split Collective Walk + Cycle-Order 1-Pass AVX2 `unrle`+`crc` (`UPW_4`, `UPW_8` vs `C`, `U`, `FT`):**
   Separating 8-lane absorbing-sentinel edge chasing (`Q`-step `batch[8][Q]` in L1d) from `WB_Flat` spelling into `2 KiB` slabs (`8×2 KiB = 16 KiB` L1d) flushed unpermuted via O(1) linked slab lists straight into `bwt_out` (eliminating `2.22 MB` tour tape, `chunk_perm`, `backward_shift`, and `unrle_in_place` scan+shift) and draining chunks in exact cycle order through crate-internal 1-pass AVX2 `unrle_chunk` + `64 KiB`-tiled PCLMULQDQ `crc::update`:
   - cuts total process CPU vs stock `C` and `U` across `seq`, `BzReader` (`W=1,2,3`), and `decode_pooled` (`W=1,2,3`),
   - recovers `>= 70%` of `FT`'s process CPU saving while holding retained tour tape at **`0 B`** (`-100%` vs `FT`'s `2,220 KiB/worker`) and spelling capacity at `<= 128 KiB` (`-75%` vs `FT`'s `512 KiB/worker`).

3. **H3 — Cache-Resident Block-Adaptive Hybrid (`HYB` vs `UPW_8`, `FT`, `C`):**
   Routing small-`m` blocks (`m <= 65_536`, where a single flat `u16` tour fits in `<= 128 KiB` = half of 256 KiB L2, 17× smaller than `FT`'s `2.22 MB`) to a bounded single-arena `WB_Flat` tour and large-`m` blocks (`m > 65_536`) to zero-tape `UPW_8` tests whether selectively combining both mechanisms dominates pure `UPW_8` under strict `<= 128 KiB` tour memory cap.

4. **H4 — Public `BzReader` Slot-Window & Real-Decoder Retention (`slots = 2*W` vs `4*W`):**
   Verify whether `WB_L`, `UPW_8`, and `HYB` retain their worker CPU and RSS gains inside the actual public `BzReader::parallel` (at default `4*W` and `2*W` slots) as well as `decode_pooled` (`W=1..3`), with exact per-thread `/proc/thread-self/schedstat` attribution.

## 2. Exactness, Safety, and Guard-Corpus Gates (Mandatory Pre-Timing Gate)

All candidate arms must pass **before** any timed run is scored:
1. **Zero new `unsafe`:** All new overlay modules declare `#![forbid(unsafe_code)]`. Crate-internal `rle::unrle_chunk` calls only the existing audited `unrle_avx2_2load` loop with zero new unsafe blocks beyond exposing the clean AVX2 prefix stop offset.
2. **Full Wikidata `×4` byte-for-byte parity:** `100%` match against independent Python `bz2.decompress` (`838,800,784` B, `1,724` blocks, ordered little-endian `u64` fold `2207528678264994632`; single-copy `wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `wikidata.raw` SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`) across all arms × all routes (`seq`, `bz_w1..3`, `pool_w1..3`).
3. **Edge, periodic, RLE1-seam, and malformed-stream parity:**
   - Valid edge streams: empty, 1-byte, single-byte run (`4096+` crossing `SLAB` boundaries), RLE1 seam-crossing quads at exact `SLAB-3..SLAB+3` offsets (`2045..2051`, `4093..4099`), alternating, Fibonacci 500k, periodic mixed (levels 1 & 9), random 300k, all-256-byte, multi-stream.
   - Malformed streams: truncated prefixes, `RunUnfinished` right at chunk seams (`SLAB-4`, `SLAB`, `SLAB+1`), single-bit flips, corrupted block/stream CRCs — exact `Ok`/`Err` and `ErrorKind` parity vs stock `mibz2` across both sequential `decode()` and parallel `BzReader::parallel(..., 2)`.
4. **Guard corpora (`text`, `runs`, `records`, `random`, `pattern`, `onebyte`):** Byte-exact parity and no `> 1.03x` CPU regression on non-Open or edge regimes.

## 3. Measurement Plan & Decision Rules

- **Primary metric (shared VM):** Paired process CPU (`os.wait4` `ru_utime + ru_stime` in ms, plus timed-pass `/proc/self/stat` ticks and exact `/proc/thread-self/schedstat` `run_ns` in `--cfg diag`), alongside wall ms, peak RSS (`VmHWM` KiB), `minflt`, and retained per-worker buffer capacities.
- **Stage 0 (Exactness & Structural Census):** Verify all exactness gates + exact 233-block Wikidata census of `WB_Flat` action-class sizes (`act2/act4/act8/act16/act_long` bytes, `long_spelling` live/cap bytes, `short16` cap, `m <= 65_536` block share, `UPW` chunk/tail counts).
- **Stage 1 (Parameter Screen on `seq`):** Screen `UPW_8` (`SLAB in {2048, 4096}`, `Q in {32, 64}`) and `HYB` (`M_CUT in {65536, 98304}`) over 3 balanced rounds to lock one configuration before full multi-route confirmation.
- **Stage 2 (Multi-Route Paired Confirmation):** 7 balanced randomized rounds across 7 arms (`U`, `C`, `FT`, `WB_L`, `UPW_4`, `UPW_8`, `HYB`) × 7 routes (`seq`, `bz_w1..3`, `pool_w1..3`) plus `bz_w3` `slots=2*W` check, plus quiet 3-rep `--cfg diag` stage-by-stage and per-thread `schedstat` dissection.
- **Frozen Decision Rules:**
  - **PASS (H1 standalone rescue):** `WB_L/U <= 0.975` process CPU on `seq` and `<= 0.985` on parallel routes, with `WB_L/C RSS <= 1.02`.
  - **PASS (H2 zero-tape phase split):** `UPW_8/U <= 0.955` worker/process CPU across `seq` and `pool_w1..3`, `UPW_8` tour tape = `0 B`, `UPW_8/C` RSS `<= 1.05` (and `< FT/C` RSS across all parallel routes).
  - **PASS (H3 hybrid):** `HYB` beats both `UPW_8` and `C`/`U` with tour tape `<= 128 KiB`.
  - **STOP / SCOPED FINDING:** If any arm misses its frozen CPU or RSS gate, record the exact stage-by-stage mechanism and do not promote it to production `src/` or physical i9 queueing without a distinct justified rescue.
