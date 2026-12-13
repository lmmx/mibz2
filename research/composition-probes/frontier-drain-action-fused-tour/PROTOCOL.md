# Protocol: Priority-Frontier Draining Bounded-Ring Tour, Sequential Fused RLE1+CRC32 Actions, and Dual-Purpose CRC-Action Flat Spelling

**Investigation:** `decoder-composition--frontier-drain-action-fused-tour`  
**Mechanism:** `frontier-drain-ring-tour-crc-action-flat`  
**Frozen before any measured comparison.**  
**Safety & Scope:** `#![forbid(unsafe_code)]` across all new overlay modules; zero modifications to repository `src/`, public APIs, or defaults. All overlay binaries compile into an isolated scratch tree under `target/frontier-drain/`.

## 1. Question & Prior Context

PRs #3070 and #3072 proved that combining immediate flat spelling (`Flat`) with 96-anchor 8-lane absorbing-sentinel touring (`Tour`) delivers a super-additive `-7%..-10%` process CPU reduction over unmodified stock `mibz2`, because `Tour` separates Phase 1 (dependent `edges[j]` chase) from Phase 2 (sequential emission from `inline16 + spelling` directly into `out`). However, Seat D's i9 readbacks (`2026-12-12-sentinel-tour-paid-readback.md`, `2026-12-12-tour-release-readback.md`, `2026-12-12-1607-physical-issue.md`) and PR #3073 (`open-four-lane-shared-actions`) exposed three concrete physical obstructions:

1. **Tour tape RSS & DRAM bloat:** `Tour`'s 96 independent `Vec<u16>` tapes retain `2,168 KiB/worker` (`+17.3 MiB` across 8 workers, pushing 8W RSS to `1.09×–1.19×` and adding `+0.42 GB/pass` DRAM traffic on i9). Meanwhile, PR #3073 showed that local quantum decoupling (`QD_8_4K_A64_Q128`) inside `lanes.rs` still loses (`1.010×`) because it retains 8×4 KiB slabs, chunk permutation, tail shifting, and `~110` L1/L2 phase switches per block.
2. **Post-walk `unrle_in_place` full-block reread:** Even in `Tour`, Phase 2 writes `900 KiB` of raw BWT bytes to `out` (evicting L1d/L2), and then `decode_owned` / `decode_block` re-reads the entire `900 KiB` for `find_runs_avx2`, in-place RLE1 shifting, and `crc32`. Earlier `forward-rle1-crc-fusion` (`dead-ends.tsv:29`) failed on out-of-order 4-lane slabs because 86.4% of lanes change length; **in `Tour`, Phase 2 emits in strict sequential cycle order (`0 -> follower[0] -> ...`)**, removing every out-of-order lane stitch obstruction.
3. **`Flat` permanent `512 KiB` spelling bloat:** `Flat` retains dead intermediate concatenations and un-deduplicated `LONG` words (`313 KiB` live inside `524 KiB`), overflowing the `256 KiB` L2 cache, whereas PR #3073 proved `LONG` (`>= 16 B`) visits emit `81.3%` of all bytes from only `43.5 KiB` of L2-resident `self.spelling` when deduplicated.

This investigation tests three synergistic, previously untested mechanisms:

1. **Priority-Frontier Draining Bounded-Ring Tour (`FD`):** Replaces the `96 × Vec<u16>` (`2.22 MB`) tape with a single strictly bounded page ring (`64 KiB` or `128 KiB`, `512 B` pages) + priority cycle-frontier lane dispatch. Finished prefix chains starting at `frontier_seg` drain sequentially into Phase 2 only when ring pressure hits or the tour completes (preserving coarse Phase-1/Phase-2 L1/L2 separation, zero slabs, zero chunk permute, zero tail shift). If the ring ever fills while `frontier_seg` is in flight, the frontier lane drains directly to the sequential consumer with zero pages needed, proving deadlock-free strictly bounded memory for every input.
2. **Sequential Phase-2 Fused `Spell + RLE1 + CRC32` — Two Consumer Representations:**
   - **`StripeFused` (`SF`):** Emits directly into `out` in `8 KiB` L1d-hot stripes, running existing AVX2 `find_runs` and PCLMULQDQ `crc::update_with` immediately while the stripe is 100% L1d-resident (eliminating the `900 KiB` post-walk `unrle_in_place` pass and moving only `8 KiB` on rare RLE1 stripes).
   - **`ActionMonoid` (`AM`):** Precompiles each `LONG` dictionary word (`>= 16 B`, emitting `81.3%` of bytes) into an exact `RLE1 × CRC32` semidirect-product monoid action `(rle_clean, head_byte, head_run, tail_byte, tail_run, word_crc, crc_shift)`. Clean seam-safe `LONG` visits copy bytes once and fold the CRC in O(1) via exact GF(2) polynomial combine without re-scanning for RLE1 or per-byte CRC32.
3. **Dual-Purpose CRC-Action `LONG`-Dedup `Flat` Spelling (`AF`) with Lifetime-Multiplexed Arena:** Uses `Flat` zero-DAG immediate concatenation during `eliminate` inside a `384 KiB` reusable byte arena (`shared_arena`), then at `seal()` leaves short words (`< 16 B`) unhashed in `inline16` while computing each `LONG` band's exact CRC32 once — using that exact `word_crc` simultaneously as a zero-extra-hash `1024`-slot direct-mapped deduplication key (compacting live `LONG` spelling to `~43.5 KiB` L2-resident) and (under `AM`) as the precompiled emission action. Once `seal()` finishes, `shared_arena` (`384 KiB`) is reclaimed as `FD`'s bounded tour ring during `walk` (disjoint lifetimes -> zero stacked RSS).

## 2. Corpus, Controls & Arms

- **Primary Corpus:** Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, `209,700,196` decoded bytes, `wikidata.raw` SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`), evaluated at `×4` resident (`1,724` blocks, `838,800,784` bytes, ordered LE `u64` fold `2207528678264994632`).
- **Build settings:** `rustc 1.99.1`, `--edition=2021 -Copt-level=3 -Ccodegen-units=1 -Clto=fat --cfg feature="pooled-division"`.
- **Arms:**
  - `U`: Unpatched stock `mibz2` (independent binary, zero runtime switches).
  - `C`: Same-binary control (stock `Open` + `lanes::walk` + `unrle_in_place`/`finish`).
  - `FT`: Unbounded `Flat + Tour` (`96 × Vec<u16>` + `512 KiB` Flat tape; PR #3072 reference).
  - `FD_64`: Frontier-draining ring (`64 KiB` cap, `N=64`), unfused `RawOut`, stock dictionary.
  - `FD_128`: Frontier-draining ring (`128 KiB` cap, `N=64`), unfused `RawOut`, stock dictionary.
  - `FD_SF`: `FD_128` + L1-hot `8 KiB` `StripeFused` `Spell + RLE1 + CRC32`, stock dictionary.
  - `FD_AM`: `FD_128` + `LONG`-word `ActionMonoid` `RLE1 × CRC32`, stock dictionary.
  - `FD_SF_AF`: `FD_128` + `StripeFused` + `ActionFlat` (`384 KiB` lifetime-multiplexed arena, `LONG`-only CRC dedup).
  - `FD_AM_AF`: `FD_128` + `ActionMonoid` + `ActionFlat` (`384 KiB` lifetime-multiplexed arena, dual-purpose CRC-action hash).

## 3. Pre-Timing Exactness & Malformed-Input Gates

Every arm MUST pass 100% before any timed observation is collected:
1. Unit + differential suite (`test_edge`): empty, 1B, single-run, RLE1 4-run across stripe seams, RLE1 expanding >2×, EOF-truncated RLE1 (`cccc` with no count byte -> exact `UnexpectedEof`), alternating, Fibonacci 500k, periodic multi-cycle (falling back cleanly without corruption), doubling 880k, random 300k, all-256-byte, multi-stream, and 45+ truncated/corrupt/bit-flipped streams across `seq`, `bz_w2`, and `pool_w2`.
2. Isolated `cargo test --lib open::` + `rle::` + `crc::` on the overlay crate.
3. Full Wikidata `×4` byte-for-byte parity against `wikidata.raw` across all arms on `seq`, `bz_w2`, and `pool_w2`, with exact engagement invariants (`932/1,724` Open admissions, `0` unexpected fallbacks on valid single-cycle blocks).

## 4. Experimental Grids & Frozen Decision Rules

Because this host is a shared 2-vCPU Xeon 2.30 GHz VM, paired process CPU (`os.wait4` `ru_utime + ru_stime` across 1 warmup + 1 timed pass and timed-pass `/proc/self/stat` ticks) is the primary steal-immune compute metric alongside wall ms, `VmHWM` peak RSS, `minflt`, and per-thread `/proc/thread-self/schedstat`.

- **Stage 1 (9-Arm Mechanism Screen, 5 balanced randomized rounds):** `seq`, `bz_w2`, `pool_w2` across all 9 arms (`135` timed child processes) + `bz_w8` / `pool_w8` single-pass RSS scaling audit.
- **Stage 2 (7-Route Confirmation, 5 balanced randomized rounds + 3-rep stage dissection):** `U`, `C`, `FT`, and the top 2 surviving candidates across all 7 routes (`seq`, `bz_w1..3`, `pool_w1..3`, `175` timed child processes).

**Frozen Decision Rules:**
- **H1 (Bounded Frontier-Drain Ring):** PASS if `FD_128` retains `>= 85%` of `Tour`'s CPU reduction vs `C` while keeping tour arena capacity `<= 132 KiB` (`>= 16×` smaller than `2,168 KiB`) and `bz_w8` RSS `<= 1.04× C`.
- **H2 (Sequential Fused `Spell + RLE1 + CRC32` & Action Monoid):** PASS if `FD_SF` or `FD_AM` improves paired process CPU over unfused `FD_128` by `>= 1.5%` on `seq` and `>= 1.0%` on `bz_w2`/`pool_w2`; separates L1-stripe hardware `clmul+avx2` (`FD_SF`) from GF(2) `LONG`-word action monoid (`FD_AM`).
- **H3 (Full Composition `FD_*_AF`):** PASS if the winning composed arm achieves paired process CPU `<= 0.92× U` across `seq`, `bz_w1..3`, `pool_w1..3`, AND `bz_w8` peak RSS `<= 1.04× U` (`<= 450 KiB` total extra per-worker arena vs `FT`'s `2,584 KiB`).
- **Boundary:** VM diagnostic only; no production `src/` edits, no i9 wall speed claim, and no physical workstation queue entry from this investigation.
