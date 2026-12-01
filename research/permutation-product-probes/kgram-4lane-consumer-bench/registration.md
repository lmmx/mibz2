# Registration: Diagnosing the 4-lane regression on sparse `k`-gram BWT first-return maps and testing zero-`memcpy`, 32-byte inline, unified-span, and direct-span64 consumers

Frozen on 1 December 2026 on `origin/master` `b7c881dc` before any implementation, corpus build, or timing measurement. Claim: `permutation-product-discovery`.

## Primary sources and unanswered question

The preceding prebuilt consumer study ([`2026-12-01-return-band-consumer-witness.md`](../../../frontier/atlas/products/2026-12-01-return-band-consumer-witness.md), commit `6c6cb151`; probe commit `a8aa7bd3`) established on the 116 held-out primary Wikidata blocks (`104,398,845` B) that a single contiguous 3-gram BWT interval (`top_3gram_edge_1lane`) matches or beats RePair `F1b` in 1-lane consumer speed (`31.92–33.14 ms` warm, `52.03–52.82 ms` cold vs `F1b` `31.82–33.94 ms` warm, `51.96–54.27 ms` cold) at `20.2%` smaller total bytes (`40.77 MB` vs `51.08 MB`) with zero RePair grammar pass.

However, switching from 1-lane to 4-lane traversal exposed an unexpected divergence:
- `ctrl_open_fwd`: `120.11 -> 92.75 ms` warm (`0.772x`), `208.44 -> 133.59 ms` cold (`0.641x`);
- RePair `F1b -> F4a`: `31.82 -> 29.38 ms` warm (`0.923x`), `51.96 -> 44.04 ms` cold (`0.848x`);
- `top_3gram_edge`: `33.14 -> 49.03 ms` warm (`1.479x`, `+48–54%` regression), `52.82 -> 67.11 ms` cold (`1.271x`);
- `top_2gram_edge`: `44.71 -> 73.93 ms` warm (`1.654x`, `+65–71%` regression), `74.97 -> 96.23 ms` cold (`1.284x`).

The suspected mechanisms are:
1. High `LONG` (`> 16 B`) visit share and branch entropy in `k`-gram return words (0% literals, mean length `22–37 B`), causing frequent unpredictable `len != LONG` branches and `copy_from_slice` (`memcpy`) calls inside the 4-lane loop;
2. System V x86-64 ABI caller-saved register clobbers across four interleaved `memcpy` sites plus four per-step lane-end bounds registers (`e0..e3`), forcing heavy stack spills/reloads across the 4-lane loop;
3. Three dependent memory hops (`edges[j] -> lens[c]+inline16[c] -> spelling[s..]`) for every `LONG` word, unlike a direct span edge.

This experiment resolves three concrete questions on the frozen 116 held-out primary Wikidata blocks:

- **Q1 (Structural diagnosis & pure loop-mechanism isolation):** Measure the exact word-length distribution (`1 B`, `2..=16 B`, `17..=32 B`, `33..=64 B`, `> 64 B`), `LONG (>16 B)` and `>32 B` visit shares, distinct word counts, and binary branch entropy `H(len > 16)` across `ctrl_open`, `ref_f1b`, `top_2gram`, and `top_3gram`. Holding the exact `inline16` representation bytes fixed (modulo `+16 B/block` trailing `spelling` pad), test whether pre-trimmed `safe_steps` (removing per-step `e0..e3` bounds checks) plus a safe zero-`memcpy` 16-byte chunk copy loop (`inline16_chunk16` in 1-, 2-, and 4-lane) cures the 4-lane regression.
- **Q2 (Representation & layout comparison on `top_3gram` and `top_2gram`):** Compare four distinct exact prebuilt consumer layouts on identical anchor sets, all `#![forbid(unsafe_code)]`, charging every table, metadata word, and padding byte:
  1. `inline16_orig`: exact baseline from `return-bands-consumer-bench` (`4 B/anchor` edges + `16 B` `inline16` + `1 B` `lens` + `spelling`, `emit_word_bounded` with `copy_from_slice` and per-step `end`);
  2. `inline16_chunk16`: same `WordDict` + `+16 B/block` trailing `spelling` pad, pre-trimmed `safe_steps` + zero-`memcpy` 16-byte chunk loop (`1L / 2L / 4L`);
  3. `inline32_chunk32`: `4 B/anchor` edges + `32 B` `inline32` + `1 B` `lens` + `spelling` (words `> 32 B`, `+32 B/block` pad), pre-trimmed `safe_steps` + zero-`memcpy` 32-byte chunk loop (`1L / 2L / 4L`);
  4. `flat_span_chunk16`: `4 B/anchor` edges + `8 B/word` packed `u64` `(len: u32, start: u32)` spans + single contiguous `spelling` arena (`+16 B/block` pad), zero `inline`/`LONG` branch, pre-trimmed `safe_steps` + zero-`memcpy` 16-byte chunk loop (`1L / 2L / 4L`);
  5. `direct_span64_chunk16`: `8 B/anchor` packed `u64` edge `(len: 20b | start: 20b | next_j: 24b)` + single contiguous `spelling` arena (`+16 B/block` pad), zero dictionary table (`inline`/`lens`/`spans`), cutting dependent loads per visit from 3 to 2, zero `inline`/`LONG` branch, pre-trimmed `safe_steps` + zero-`memcpy` 16-byte chunk loop (`1L / 2L / 4L`; falls back to unpacked side arrays if `m >= 2^24` or `spelling.len() >= 2^20` or `max_len >= 2^20`, recorded in `wide_blks`).
- **Q3 (Cross-target generality on RePair `F4a`):** Test whether `inline16_chunk16` and `direct_span64_chunk16` also improve 4-lane consumer speed on RePair `F4a` relative to `ref_f4a_orig_4lane`.

## Contract, scope, and non-claims

- Standalone probe crate under `research/permutation-product-probes/kgram-4lane-consumer-bench/` (`#![forbid(unsafe_code)]`, public `mibz2` API only, zero edits to `src/`, root `Cargo.*`, `bench/`, or `frontier/atlas/catalog.json`, zero workstation runs).
- Prebuilt consumer measurement only: offline construction time is measured and reported separately per arm, never conflated with online construction or decoder adoption.
- **Exactness contract:** exact first-return map of `p = FL` on anchor set `A` containing `orig_ptr`, emitting `F[x] = L[FL[x]]` in exact cyclic order from `orig_ptr` (repeating periodic orbits to length `n`). Every arm must pass 100% byte identity against `mibz2::bwt::walk` on:
  - A synthetic exactness suite covering `n = 1`, `n = 2`, periodic `(abac)^4` and `(abac)^64`, `run_heavy`, `json_rep`, `dense_lcg`, and an explicit multi-chunk long-word + tight lane-boundary stress fixture (`long_boundary`, with words spanning `1..96 B` right up to every lane split) across every layout and lane count (`1L / 2L / 4L`);
  - All `25 arms x 116 held-out blocks = 2,900` real-block exactness checks before any timing pass begins.
- **Pre-trimmed `safe_steps` boundary invariant:** for chunk size `K in {16, 32}`, a lane's hot-loop prefix `safe_steps[k]` is the largest `s <= steps[k]` such that every step `t < s` ends at `end_off = byte_off[t] + word_len[t]` satisfying `end_off + (K - 1) <= lane_end[k]`. Because any chunk write begins at `p < end_off`, its highest written index is `p + K - 1 <= end_off + K - 2 < lane_end[k]`, strictly disjoint from lane `k + 1`. The remaining `steps[k] - safe_steps[k]` steps run sequentially with exact-length slice copies after the hot loop.
- **Full byte accounting (no hidden buffer, transcript, selector, or uncharged padding):**
  - `inline16_orig` / `inline16_chunk16`: `4 * edges.len() + 4 * extra.len() + 16 * inline16.len() + lens.len() + spelling.len() + lane_meta_bytes`;
  - `inline32_chunk32`: `4 * edges.len() + 4 * extra.len() + 32 * inline32.len() + lens.len() + spelling.len() + lane_meta_bytes`;
  - `flat_span_chunk16`: `4 * edges.len() + 4 * extra.len() + 8 * spans.len() + spelling.len() + lane_meta_bytes`;
  - `direct_span64_chunk16`: `8 * edges64.len() + fallback_bytes + spelling.len() + lane_meta_bytes`;
  - `spelling.len()` includes the `+16 B` or `+32 B` trailing pad per block; `lane_meta_bytes` is exact `std::mem::size_of::<Lane2>()` or `size_of::<Lane4>()` (`0` for 1-lane).

## Frozen arm matrix (25 arms)

| # | Arm | Anchor family | Layout / emission | Lanes |
|---:|---|---|---|---:|
| 1 | `ctrl_open_fwd_4lane` | `l_le_16` (shipped Open `v0.5.23`) | `inline16_orig` | 4 |
| 2 | `ref_f1b_orig_1lane` | RePair `F1b_repair_unb` (`tau=2`, unb) | `inline16_orig` | 1 |
| 3 | `ref_f4a_orig_4lane` | RePair `F1b_repair_unb` (`tau=2`, unb) | `inline16_orig` | 4 |
| 4 | `ref_f4a_chunk16_4lane` | RePair `F1b_repair_unb` (`tau=2`, unb) | `inline16_chunk16` | 4 |
| 5 | `ref_f4a_direct64_4lane` | RePair `F1b_repair_unb` (`tau=2`, unb) | `direct_span64_chunk16` | 4 |
| 6 | `top_3gram_orig_1lane` | `I(top_3gram) U {orig_ptr}` | `inline16_orig` | 1 |
| 7 | `top_3gram_orig_4lane` | `I(top_3gram) U {orig_ptr}` | `inline16_orig` | 4 |
| 8 | `top_3gram_chunk16_1lane` | `I(top_3gram) U {orig_ptr}` | `inline16_chunk16` | 1 |
| 9 | `top_3gram_chunk16_2lane` | `I(top_3gram) U {orig_ptr}` | `inline16_chunk16` | 2 |
| 10 | `top_3gram_chunk16_4lane` | `I(top_3gram) U {orig_ptr}` | `inline16_chunk16` | 4 |
| 11 | `top_3gram_inline32_1lane` | `I(top_3gram) U {orig_ptr}` | `inline32_chunk32` | 1 |
| 12 | `top_3gram_inline32_2lane` | `I(top_3gram) U {orig_ptr}` | `inline32_chunk32` | 2 |
| 13 | `top_3gram_inline32_4lane` | `I(top_3gram) U {orig_ptr}` | `inline32_chunk32` | 4 |
| 14 | `top_3gram_flat_1lane` | `I(top_3gram) U {orig_ptr}` | `flat_span_chunk16` | 1 |
| 15 | `top_3gram_flat_2lane` | `I(top_3gram) U {orig_ptr}` | `flat_span_chunk16` | 2 |
| 16 | `top_3gram_flat_4lane` | `I(top_3gram) U {orig_ptr}` | `flat_span_chunk16` | 4 |
| 17 | `top_3gram_direct64_1lane` | `I(top_3gram) U {orig_ptr}` | `direct_span64_chunk16` | 1 |
| 18 | `top_3gram_direct64_2lane` | `I(top_3gram) U {orig_ptr}` | `direct_span64_chunk16` | 2 |
| 19 | `top_3gram_direct64_4lane` | `I(top_3gram) U {orig_ptr}` | `direct_span64_chunk16` | 4 |
| 20 | `top_2gram_orig_1lane` | `I(top_2gram) U {orig_ptr}` | `inline16_orig` | 1 |
| 21 | `top_2gram_orig_4lane` | `I(top_2gram) U {orig_ptr}` | `inline16_orig` | 4 |
| 22 | `top_2gram_chunk16_4lane` | `I(top_2gram) U {orig_ptr}` | `inline16_chunk16` | 4 |
| 23 | `top_2gram_inline32_4lane` | `I(top_2gram) U {orig_ptr}` | `inline32_chunk32` | 4 |
| 24 | `top_2gram_flat_4lane` | `I(top_2gram) U {orig_ptr}` | `flat_span_chunk16` | 4 |
| 25 | `top_2gram_direct64_4lane` | `I(top_2gram) U {orig_ptr}` | `direct_span64_chunk16` | 4 |

## Corpus, split, environment, repeats, and validity gate

- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data` (`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`) via `bench/wikidata.py` (exact SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 233 primary blocks with `1/64 <= r/n < 0.21`).
- **Held-out split:** last 116 of the 233 primary blocks (`104,398,845` decoded bytes), matching `ideal-permutation-structures` and `return-bands-consumer-bench`. Zero parameters fitted on held-out.
- **Builds:** both **baseline x86-64** (`cargo build --release`) and **`-C target-cpu=native`** (`RUSTFLAGS="-C target-cpu=native" cargo build --release`).
- **Execution:** pinned to CPU 0 (`taskset -c 0`), single-threaded, reusable `out` buffer (`n + 32` B), **7 interleaved order-reversed repeats** (forward arm order on even repeats, reversed on odd repeats) under both:
  - **Warm:** untimed per-block warm-up immediately before timing block `i`, summed over all 116 blocks;
  - **Cold/streaming:** 64 MiB cache-eviction sweep (`> 45 MiB` L3) immediately before timing the full 116-block pass.
- **Contention validity gate:** log `/proc/loadavg` at start, each repeat, and end. If `ctrl_open_fwd_4lane` repeat `max / min > 1.25` in warm or cold mode, mark that timing run **VOID (contended)** and retain its raw data without using it to claim a witness.
- **Time budget:** `<= 600 s` total timing wall across valid runs (plus build/corpus prep).

## Frozen decision rules (C2: never relaxed after data)

1. **Q1 (Pure loop-mechanism regression cure on `inline16`):** `top_3gram_chunk16_4lane` (or `_2lane`) **CURES THE 4-LANE REGRESSION** iff:
   - 100% exact byte identity on all synthetic and held-out checks;
   - Uncontaminated control spread (`ctrl_open_fwd_4lane` `max / min <= 1.25` in warm and cold);
   - Median wall strictly faster than `top_3gram_orig_1lane` (ratio `< 1.00x`, zero `min..max` repeat overlap) AND strictly faster than `top_3gram_orig_4lane` (zero `min..max` overlap) in **both** warm and cold modes across **both** baseline and native builds.
2. **Q2 (`F4a`-grade 4-lane `top_3gram` prebuilt witness):** A `top_3gram` multi-lane arm earns **VERIFIED `F4a`-GRADE PREBUILT WITNESS (PASS)** iff:
   - 100% exact byte identity and uncontaminated control spread (`<= 1.25x`);
   - Full charged representation bytes `<= ref_f4a_orig_4lane` (`51.09 MB`) AND `<= ctrl_open_fwd_4lane` (`59.79 MB`);
   - Median wall `<= ref_f4a_orig_4lane` (ratio `<= 1.00x` vs `ref_f4a_orig_4lane`, AND `<= 0.35x` vs `ctrl_open_fwd_4lane`, with zero `min..max` overlap vs `top_3gram_orig_1lane`) in **both** warm and cold modes across **both** baseline and native builds.
   - Report all arms' exact ratios against `ctrl_open_fwd_4lane`, `ref_f4a_orig_4lane`, and `top_3gram_orig_1lane` (plus `top_2gram` ratios vs `top_2gram_orig_1lane`).
3. **Q3 (Cross-target RePair `F4a` speedup):** `ref_f4a_chunk16_4lane` or `ref_f4a_direct64_4lane` earns **VERIFIED `F4a` CONSUMER IMPROVEMENT (PASS)** iff:
   - 100% exact byte identity and uncontaminated control spread (`<= 1.25x`);
   - Median wall `<= 0.95x` of `ref_f4a_orig_4lane` with zero `min..max` repeat overlap in **both** warm and cold modes across **both** baseline and native builds (reporting full byte delta honestly).
