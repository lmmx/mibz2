# `c4-fresh-output-0543` — Fresh Whole-Output Elimination Study

Baseline: `v0.5.43` (`1da4e7955`, `src/` identical to tag `v0.5.43`).
Branch: `research/c4-fresh-output-0543`.
Primary contract: **fresh whole output** (`decode_direct_within(..., usize::MAX, usize::MAX)` / `decode_parallel`, output `Vec<u8>` dropped between calls).
Separately labelled control: **reusable output** (`try_decode_into` on a pre-faulted buffer).

## Verdict

Keep `research/c4-fresh-output-0543` as a **verified research checkpoint**; do **not** merge directly to `master` yet.

M3 + M1 + M2 eliminate measurable work with zero new `unsafe`, zero rank/chase kernel rewrites, zero pre-touch/prefault repetition, and full test parity (`414/414` default `--lib`, `48/48` `--features pooled-division --lib -- placed`). However, exact Cachegrind counters and 10W VM timings exposed two concrete follow-ups that should land before any i9 qualification run:

1. **`spell_program_page` long-word copy overhead:** `spell_forward_frames_crc` delegates to `spell_program_page` (`src/open/out_tail_tour.rs:894-955`) on 1 KiB (`U16_PAGE_BYTES`) chunks. That function calls `copy_from_slice` (`__memcpy_avx_unaligned_erms`) on `ChunkHit::Long` and drops into a scalar `copy_from_slice` loop whenever `d + (cnt - wi) * INLINE > dst_len` (within 8 KiB of block end), whereas `spell_direct_crc` used `copy_long_slice`. This added `+6,029,262 Ir` / `+554,973 D1mw` / `+9,124 DLmw` in `__memcpy_avx_unaligned_erms`, offsetting a large fraction of the `-15,842,774 Ir` chase saving.
2. **Oversubscribed 10W pending double-copy:** under 2.5× vCPU oversubscription on the 4-vCPU VM, preempted earlier threads still leave `take_carved() == None` often enough that `capture_from_forward` copies `queues_buf -> tape`. Although 10W minor faults still fell sharply (`-518` to `-3,522`), `wikidata 10W reuse` J hit `1.2098 [1.0797, 1.3557]` and D 10W fresh points sat at `1.048–1.072`.

> **VM vs i9 boundary:** every timing, fault, RSS, and Cachegrind number below was measured on a 4-vCPU Xeon Linux VM (except the `v0.5.43` physical profile cited from `research/cost-map/calibrations/v0.5.43/calibration.json`). No i9 claim is made until a paired D/J qualification run executes on the i9 host.

---

## Constraints Checked

- **Zero new `unsafe`:** `git diff -- src/ | grep -E "^\+.*unsafe"` is empty.
- **No rewrite of rank/chase kernels:** `run_out_u16_const_bits` and rank-front kernels are untouched.
- **No repeat of pre-touch / prefault:** prior STOP results (`output-extent-admission`, `owned-huge-first-touch`, `direct-prefault-128k-readback`) establish that pre-touching `dst` merely moves kernel zero-fill cost; none was attempted.
- **Byte-exact & malformed-input parity:** `cargo test --lib` (`414 passed, 0 failed, 7 ignored`), `cargo test --features pooled-division --lib -- placed` (`48 passed, 0 failed`), outside-the-clock FNV-1a parity vs `mibz2::decode` on every benchmark round, `ulimit -v 131072` on `small-54k`/`runs`/`all256`, and `public` `decode_parallel` (4W) on `wikidata`, `c04`, `small-54k`, `runs`, `pattern-gen`, `all256`.

---

## Exact `v0.5.43` Physical Profile & 7-Category Decomposition

Source: `research/cost-map/calibrations/v0.5.43/calibration.json`.

- `MODE: whole` (`wikidata x4`, 10T, `838.8 MB` = `204,786` 4 KiB pages): **103.89 ms wall**, **1001.97 ms CPU** (`775.27` user + `226.70` kernel, `9.64×` parallelism, `5.077 GHz`).
  - Kernel breakdown (core-ms): `spelling` `170.29`, `chase_or_walk` `41.11`, `pass1` `7.52`, `rank_front` `2.43`, `other_overhead` `2.03`, `libc` `1.20`, `rle1` `1.16`, `induction` `0.68`, `mtf_rle2` `0.14`, `joined_front` `0.06`, `wiring` `0.05`, `magic_scan` `0.03`, `huffman_scan` `0.01`, `crc` `0.00`, `fallback_bwt` `0.00`.
- `MODE: memory` (10T): **103.53 ms wall**, **967.41 ms CPU** (`949.43` user + **`17.99` kernel**, `9.34×` parallelism, `5.146 GHz`).
- `MODE: one` (1T): **229.61 ms wall**, **229.61 ms CPU** (`192.76` user + **`36.85` kernel**, `5.430 GHz`, `35.82` in `rle1`).

| Cost Category | `v0.5.43` Observation (`wikidata x4`, 10T) | Eliminable Without Pre-touch? |
|---|---|---|
| 1. Required final stores | `838.8 MB` sequential output write (`spelling` user `165.67` core-ms) | No (floor) |
| 2. Kernel zeroing | `226.70` core-ms total: `~200–211` core-ms `dst` pages (unavoidable on fresh 4 KiB anon memory), plus `10.29–18.35 MB` fresh `Slab` frames and `11.6–15.2 MB` eager scratch zero-fills | `dst` no; `Slab` (M2) and eager scratch (M3) yes |
| 3. User zero-init (`memset`) | `edges.resize(need, 0)` (`9.00 MB`), `syms` overlay (`4.05 MB`), `dense.out.resize` (`2.10 MB`), `construct_capped` `out.resize` | Yes for unused tails / demand-zero empty allocs (M3) |
| 4. Duplicate writes | `BackDirect` writes `218.35 MB` (`x4 4W`), `48.65 MB` (`x4 10W`), `140.61 MB` (`c04 4W`) to `dst` tail before `spell_direct_crc` overwrites it | Yes — chase into warm `queues_buf` (M1) |
| 5. Relocation | `evacuate_to_edges_u16_with` copies `25.8–48.4%` of `backD` (`60.01 MB` `x4 4W`, `64.05 MB` `c04 4W`, `49.36 MB` `c00 4W`); `reserve_past` does 0 copies on ordinary corpora (`epochs=1`), 1 fresh epoch (`rp_fresh=1`) on expansion guards (`epochs=2`) | Yes — M1 eliminates all `evac` on forward-frame blocks |
| 6. Edit / CRC traversals | `rle1` `10.40` core-ms (`1.04%`), `crc` `38.76` core-ms (`3.87%`, 16 KiB L1d-tiled) | Out of scope (prior STOPs near floor) |
| 7. Allocator faults (VM control) | `baseline-0543.tsv` `10W reuse` (zero `dst` faults): `wikidata` `8,335` flt / `39.92 ms` sys, `x4` `10,100` / `75.56 ms`, `c00` `7,906` / `31.85 ms`, `c04` `9,691` / `34.81 ms` | Partially (M2 + M3 reduce `Slab`/scratch faults) |

---

## Phase-1 Byte-Lifecycle Census (`census-0543.tsv`)

| Corpus | W | Direct / Total (%) | `fitsQ / total` | `excQ` | `backD` MB | `evac` MB | `Slab` fresh (MB) | `edges`+`syms`+`dense` MB | `epochs` / `rp_fresh` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata` | 4 | 192 / 232 (82.8%) | 232 / 232 | 0 | 53.85 | 14.85 | 1,420 (2.91) | 3.54 + 1.70 + 0.52 | 1 / 0 |
| `wikidata` | 10 | 36 / 232 (15.5%) | 232 / 232 | 0 | 9.70 | 2.51 | 4,209 (8.62) | 7.29 + 3.76 + 0.52 | 1 / 0 |
| `wikidata-x4` | 4 | 780 / 928 (84.1%) | 928 / 928 | 0 | 218.35 | 60.01 | 1,616 (3.31) | 3.70 + 1.70 + 2.10 | 1 / 0 |
| `wikidata-x4` | 10 | 175 / 928 (18.9%) | 928 / 928 | 0 | 48.65 | 13.15 | 5,023 (10.29) | 9.00 + 4.05 + 2.10 | 1 / 0 |
| `c00` | 4 | 224 / 340 (65.9%) | 340 / 340 | 0 | 104.35 | 49.36 | 2,900 (5.94) | 3.83 + 1.33 + 1.57 | 1 / 0 |
| `c00` | 10 | 48 / 340 (14.1%) | 340 / 340 | 0 | 22.70 | 10.98 | 8,961 (18.35) | 9.43 + 3.34 + 1.57 | 1 / 0 |
| `c04` | 4 | 310 / 373 (83.1%) | 373 / 373 | 0 | 140.61 | 64.05 | 1,574 (3.22) | 3.58 + 1.41 + 0.52 | 1 / 0 |
| `c04` | 10 | 94 / 373 (25.2%) | 373 / 373 | 0 | 42.14 | 18.96 | 6,505 (13.32) | 8.88 + 3.10 + 0.52 | 1 / 0 |

Expansion guards (`runs`, `onebyte`, `pattern-gen`, `all256`, 4W): `direct=0`, `pending=0`, `non_prog=0`, `epochs=2`, `rp_fresh=1`, `fallback=0`.

**Key finding:** `1,873 / 1,873` (`100.0%`) ordinary Open blocks fit inside the already-warm, already-dead `queues_buf` with zero extra allocation.

---

## Mechanisms Implemented (`src/`, 4 files, `+372 / -28`, 0 new `unsafe`)

1. **M3 — Lazy zero-init & no shrink-truncate (`src/open.rs`):**
   - `construct_capped`: skip truncating `out` when `out.len() >= want` (`n + INLINE`); allocate via `vec![0u8; want]` when `out.is_empty() && out.capacity() < want`; slice `&mut out[..want]` into `construct_in`, `construct_first_slot8`, `begin`, and `finish`.
   - `seat_strips`: allocate via `vec![0u32; need]` (demand-zero `alloc_zeroed`) when `self.edges.is_empty() && self.edges.capacity() < need`.
   - (`prepare_words_overlay` intentionally untouched due to its existing B5 contract.)
2. **M1 — Forward chase into warm `queues_buf` (`src/open/out_tail_tour.rs`, `src/open.rs`):**
   - Added safe `ForwardFrames<'a>` implementing `Tape` with `CODES = FRAME_CODES` (1024 `u16` codes = 2048 B/page, matching `Frame` 1-to-1).
   - Added `can_forward_frames`, `chase_forward_frames`, and `spell_forward_frames_crc` (16 KiB `CRC_TILE`). Eliminates `safe_top` checks, `evacuate_to_edges_u16_with::<512>`, and duplicate `dst`-tail writes during chase.
3. **M2 — Early length publication & post-chase claim (`src/open/out_tail_tour/program.rs`, `src/open.rs`, `src/placed/contiguous.rs`):**
   - Added `forward: bool` and `capture_from_forward` in `Program` (`#![forbid(unsafe_code)]`), copying exact `num_pages` frames (or `fallback_buf`) only when `take_carved()` returns `None`.
   - Added `carved: Vec<Option<&'a mut [u8]>>`, `publish_plan`, and `take_carved` in `Pool`/`State`; generalized `drain_pending` to advance `st.front` over published `st.plans`. `take_carved` still hands out an already-carved slice even if a later block sets `st.need != 0`.
   - Wired `try_program_ranks_slice` to publish before `chase_forward_frames`, then either spell directly on the same core (`Some(dst)`) or `capture_from_forward` (`None`).

---

## Paired Interleaved A/B Results (`ab.py`, candidate / `v0.5.43`)

All ratios are geometric mean `B / A` with 95% Student-t CI over alternating separate subprocesses. **Fresh whole output** is the primary contract; **reusable output** is shown separately as a control. Layouts: **D** = default release; **J** = `-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`.

### Ablation: M3 alone (`6×1`, single call per process — high VM noise)

**Primary — fresh whole output:**

| Corpus | W | D ratio [95% CI] | D flt | J ratio [95% CI] | J flt |
|---|---:|---|---:|---|---:|
| `wikidata` | 4 | 0.9339 [0.7833, 1.1134] | 55,568 → 55,605 | 1.0594 [0.9100, 1.2334] | 55,450 → 55,406 |
| `wikidata` | 10 | 1.0064 [0.9010, 1.1241] | 61,474 → 61,302 | 0.9226 [0.8584, 0.9916] | 61,165 → 61,366 |
| `c04` | 10 | 0.9875 [0.8488, 1.1489] | 93,798 → 93,520 | 1.1084 [0.9486, 1.2951] | 93,872 → 94,117 |

**Control — reusable output:**

| Corpus | W | D ratio [95% CI] | D flt | J ratio [95% CI] | J flt |
|---|---:|---|---:|---|---:|
| `wikidata` | 4 | 0.8604 [0.7367, 1.0048] | 4,270 → 4,262 | 0.9562 [0.8014, 1.1408] | 4,196 → 4,156 |
| `wikidata` | 10 | 1.0358 [0.9585, 1.1194] | 10,184 → 10,332 | 0.9348 [0.7234, 1.2081] | 10,348 → 10,151 |
| `c04` | 10 | 1.0000 [0.8740, 1.1441] | 11,896 → 11,604 | 0.9660 [0.7871, 1.1855] | 12,320 → 12,646 |

### Ablation: M3 + M1 (`6×3`)

**Primary — fresh whole output:**

| Corpus | W | D ratio [95% CI] | D usr (ms) | J ratio [95% CI] | J usr (ms) |
|---|---:|---|---:|---|---:|
| `wikidata` | 4 | 1.0108 [0.8887, 1.1496] | 419.7 → 408.9 | 0.9955 [0.8953, 1.1069] | 499.7 → 522.4 |
| `wikidata` | 10 | 1.0129 [0.8970, 1.1438] | 485.6 → 520.5 | 0.9803 [0.7912, 1.2145] | 516.5 → 486.9 |
| `c04` | 4 | 0.9226 [0.7995, 1.0647] | 976.1 → 925.7 | 0.9625 [0.8379, 1.1056] | 1095.0 → 974.5 |
| `c04` | 10 | 1.0210 [0.9011, 1.1568] | 1172.1 → 1185.0 | 1.0436 [0.9915, 1.0985] | 1108.9 → 1164.9 |

**Control — reusable output:**

| Corpus | W | D ratio [95% CI] | D usr (ms) | J ratio [95% CI] | J usr (ms) |
|---|---:|---|---:|---|---:|
| `wikidata` | 4 | 0.9415 [0.8038, 1.1027] | 384.3 → 354.8 | 0.9862 [0.8130, 1.1963] | 441.1 → 443.5 |
| `wikidata` | 10 | 0.9940 [0.8258, 1.1964] | 435.7 → 436.1 | 1.0750 [0.9536, 1.2120] | 386.6 → 414.2 |
| `c04` | 4 | **0.8490 [0.7486, 0.9629]** | 1003.0 → 873.6 | 0.9677 [0.8459, 1.1071] | 993.6 → 982.4 |
| `c04` | 10 | 0.9737 [0.8803, 1.0769] | 1276.2 → 1209.6 | 0.9302 [0.8611, 1.0049] | 1048.9 → 1008.6 |

### Full Stack: M3 + M1 + M2 (`m3m1m2_d.tsv` `6×3`, `m3m1m2_j_wiki.tsv` `4×2`, `m3m1m2_j_distinct.tsv` `4×2`, `m3m1m2_{d,j}_x4.tsv` `3×1`)

**Primary — fresh whole output:**

| Corpus | W | D ratio [95% CI] | D wall (ms) | D flt | D rss | J ratio [95% CI] | J wall (ms) | J flt | J rss |
|---|---:|---|---:|---:|---:|---|---:|---:|---:|
| `wikidata` | 4 | 0.9209 [0.8272, 1.0252] | 164.6 → 146.9 | 53,713 → 54,151 | 1.003× | 0.9304 [0.7249, 1.1943] | 165.0 → 159.0 | 54,217 → 54,140 | 1.007× |
| `wikidata` | 10 | 1.0721 [0.9534, 1.2055] | 174.2 → 194.8 | 58,768 → 57,646 | 0.997× | 1.0233 [0.7360, 1.4227] | 180.5 → 188.9 | 59,591 → 59,238 | 1.007× |
| `c00` | 4 | 0.9708 [0.9033, 1.0434] | 340.9 → 332.3 | 84,332 → 85,169 | 1.005× | 0.9404 [0.6663, 1.3272] | 437.8 → 425.1 | 84,241 → 86,770 | 0.992× |
| `c00` | 10 | 0.9728 [0.8379, 1.1294] | 399.8 → 368.8 | 92,939 → 91,978 | 0.995× | 0.9750 [0.7180, 1.3241] | 424.6 → 417.9 | 93,730 → 93,962 | 1.014× |
| `c04` | 4 | **0.9024 [0.8465, 0.9619]** | 356.8 → 312.7 | 84,472 → 84,829 | 1.001× | 1.0590 [0.8111, 1.3827] | 327.1 → 331.1 | 84,644 → 84,595 | 1.014× |
| `c04` | 10 | 1.0479 [0.9591, 1.1449] | 381.3 → 404.4 | 92,008 → 91,490 | 0.998× | 0.9108 [0.6860, 1.2093] | 396.7 → 370.3 | 92,259 → 91,493 | 0.996× |
| `wikidata-x4` | 4 | 1.0257 [0.0940, 11.1910] | 707.8 → 635.3 | 209,918 → 209,289 | 1.000× | 1.1870 [0.8863, 1.5896] | 556.4 → 636.2 | 209,516 → 210,132 | 0.995× |
| `wikidata-x4` | 10 | 1.0575 [0.5812, 1.9241] | 656.2 → 664.6 | 216,497 → 216,024 | 1.000× | 0.9887 [0.4536, 2.1552] | 600.8 → 569.2 | 217,052 → 216,684 | 0.997× |

**Control — reusable output:**

| Corpus | W | D ratio [95% CI] | D wall (ms) | D flt | D rss | J ratio [95% CI] | J wall (ms) | J flt | J rss |
|---|---:|---|---:|---:|---:|---|---:|---:|---:|
| `wikidata` | 4 | 0.8709 [0.6788, 1.1175] | 129.7 → 109.7 | 2,572 → 3,249 | 1.001× | 0.9869 [0.6184, 1.5751] | 135.9 → 134.2 | 2,989 → 3,558 | 1.019× |
| `wikidata` | 10 | 0.9811 [0.9042, 1.0644] | 131.3 → 125.8 | 7,703 → 6,786 | 0.996× | **1.2098 [1.0797, 1.3557]** | 135.9 → 162.9 | 8,516 → 7,430 | 1.007× |
| `c00` | 4 | 0.9452 [0.8615, 1.0371] | 287.5 → 266.2 | 5,548 → 4,834 | 1.026× | 0.9055 [0.8141, 1.0073] | 317.2 → 292.0 | 5,153 → 4,778 | 0.990× |
| `c00` | 10 | 1.0491 [0.9615, 1.1447] | 318.0 → 332.7 | 15,386 → 11,864 | 0.999× | 1.0203 [0.9136, 1.1395] | 328.4 → 325.3 | 12,804 → 14,966 | 1.008× |
| `c04` | 4 | 0.9471 [0.8330, 1.0769] | 284.0 → 273.4 | 2,430 → 2,636 | 0.995× | 0.8924 [0.7042, 1.1310] | 279.6 → 246.3 | 2,666 → 2,706 | 0.986× |
| `c04` | 10 | 0.9796 [0.8772, 1.0940] | 314.5 → 319.3 | 9,464 → 7,762 | 1.009× | 0.9441 [0.6265, 1.4229] | 305.0 → 283.3 | 10,034 → 9,620 | 0.996× |
| `wikidata-x4` | 4 | 0.9545 [0.4976, 1.8309] | 461.5 → 480.8 | 5,225 → 4,652 | 0.998× | 1.0169 [0.0976, 10.5977] | 447.1 → 471.2 | 4,181 → 4,532 | 1.001× |
| `wikidata-x4` | 10 | 0.9430 [0.4662, 1.9072] | 496.5 → 513.8 | 11,916 → 10,967 | 1.000× | 0.9644 [0.4045, 2.2994] | 441.2 → 450.3 | 11,373 → 11,212 | 0.999× |

Note: `m3m1m2_j_wiki.tsv` (`4×2`) replaced an earlier incomplete `m3m1m2_j.tsv` run that timed out before writing to disk.

### Guards, Worker Widths & Memory Limits (`guards_d.tsv`, `4×2`, D layout)

- **Worker sweep (`wikidata`, D):**
  - `1W`: fresh `0.9902 [0.8901, 1.1014]`, reuse `0.9618 [0.8875, 1.0423]` (`fb 0/0`).
  - `2W`: fresh `0.8956 [0.6782, 1.1827]`, reuse `0.9515 [0.8107, 1.1167]` (`fb 0/0`).
  - `20W`: fresh `1.0419 [0.9002, 1.2060]`, reuse `1.0045 [0.7764, 1.2997]` (`fb 0/0`, flt `59,542 → 58,998` fresh / `8,178 → 7,699` reuse).
- **Synthetic & edge guards (`fb 0/0` everywhere except `empty` `8/8` matching base):**
  - `runs` (4W/10W): fresh `0.9406` / `0.9088`, reuse `0.7745` / `1.3273 [0.9017, 1.9536]` (`12,288 KB` flat).
  - `onebyte` (4W/10W): fresh `1.0031` / `0.9912`, reuse `1.0090` / `1.1281` (`12,288 KB` flat).
  - `pattern-gen`: 4W fresh `0.8373` (flt `1,037 → 581`), reuse `0.8758`; 10W fresh `1.1493 [0.9159, 1.4421]` (`guards_d.tsv`, rss `32,300 → 34,464 KB`) and **`0.9587 [0.8389, 1.0957]`** on `6×2` recheck (`pattern_gen_10w_recheck.tsv`, wall `13.24 → 12.30 ms`, flt `942 → 1,134`, rss `27,860 → 35,008 KB` — note `ab.py` reports `max(maxrss)` and `base_d` in `baseline-0543.tsv` reached `38,040 KB`, reflecting epoch-2 racing variance across 10 threads).
  - `all256` (4W/10W): fresh `0.9314` / `0.9126` (flt `641 → 434`), reuse `0.7093` / `0.8553`.
  - `small-54k` (1/4/10W), `tiny-1k` (1/4W), `multi` (4W), `empty` (1/4W): exact hash match; `12,288 KB` flat.
- **Memory limit & public API (verified prior to report cleanup):** `ulimit -v 131072` passed on `small-54k`, `runs`, and `all256` (`fb=0`, exact hash); `decode_parallel` (4W) passed on `wikidata`, `c04`, `small-54k`, `runs`, `pattern-gen`, and `all256` (`fb=0`, exact hash).

---

## Exact Cachegrind Counter Proof (`cachegrind-summary.txt`)

`wikidata.bz2`, `1W fresh`, 1 call, 0 warmup, `--cache-sim=yes`. (Note: the outside-clock `mibz2::decode` parity call inside `c4_fresh_probe.rs` runs identically in both `base` and `cand`, producing the unchanged `run_out_u16_const_bits::Back` and `evacuate_to_edges_u16_with::<256>` counts.)

| Counter | Base (`v0.5.43`) | Cand (`m3m1m2`) | Delta | % |
|---|---:|---:|---:|---:|
| `Ir` | 5,680,959,890 | 5,678,037,099 | -2,922,791 | -0.051% |
| `I1mr` | 583,536 | 581,746 | -1,790 | -0.307% |
| `ILmr` | 7,454 | 7,463 | +9 | +0.121% |
| `D1mr` | 83,158,811 | 82,681,924 | -476,887 | -0.573% |
| `DLmr` | 7,090,587 | 7,090,412 | -175 | -0.002% |
| `D1mw` | 31,216,015 | 30,769,295 | -446,720 | -1.431% |
| `DLmw` | 6,759,225 | 6,766,088 | +6,863 | +0.102% |

Key per-function deltas (genuine eliminations vs transferred `dst` faults vs diagnosed regression):

- **Genuine eliminations:**
  - `run_out_u16_const_bits::<17|18, 12, BackDirect>` (`243.0M Ir`, `1,105,519 D1mw`, `827,223 DLmw`) → **`0`**. Replaced by `ForwardFrames` (`227.2M Ir`, **`97,043 D1mw` [-91.2%]**, **`7 DLmw` [-99.999%]**). Net `run_out_u16_const_bits`: **`-15,842,774 Ir`**, **`-1,008,486 D1mw`**, **`-827,220 DLmw`**.
  - `evacuate_to_edges_u16_with::<512>`: `679,053 Ir` → **`0`**.
  - `spell_evac_u16_crc`: `611,672 Ir` → **`0`**.
  - `spell_direct_crc`: `3,284,351 Ir` → **`0`** (replaced by `spell_forward_frames_crc` `5,438,948 Ir` + `spell_program_page` delta `+3,558,222 Ir`).
  - `__memset_avx2_unaligned_erms` (M3): `Ir -1,111,526`, `D1mw -17,237`, **`DLmw 64,361 → 46,935 (-17,426, -27.1%)`**.
  - `run_out_u16_v2_fast`: `Ir -79,398`, `D1mw -2,331`, `DLmw 2,144 → 0`.
  - Earlier single-run Cachegrind `ru_maxrss`: `264,196 → 262,516 KB` (`-1.68 MB`).
- **Honest 1-to-1 transfer (not eliminated):**
  - `spell_inline_long_avx2` `DLmw`: `2,437,759 → 3,277,198` (`+839,439`). Cold `dst` write-allocate misses moved from `BackDirect` (`827,223`) and `v2_fast` (`2,144`) into `spelling`; total `DLmw` is flat (`+0.102%`).
- **Diagnosed follow-up regression:**
  - `__memcpy_avx_unaligned_erms`: `Ir +6,029,262`, `D1mw +554,973`, `DLmw +9,124` (from `spell_program_page` calling `copy_from_slice` on `ChunkHit::Long` and within `cnt * INLINE` of block end, instead of `copy_long_slice`).

---

## Reassessment & Next Concrete Steps

1. **Fix `spell_program_page` / `spell_forward_frames_crc` long-word copies:** replace `copy_from_slice` with `copy_long_slice` (and avoid dropping out of `spell_codes_fast` on 1 KiB chunk boundaries when remaining `dst` headroom permits), eliminating the `+6.03M Ir` / `+555K D1mw` `__memcpy_avx_unaligned_erms` regression.
2. **Gate `ForwardFrames` vs direct-to-`tape` chase on pending blocks:** measure whether skipping `queues_buf -> tape` copy when a block is clearly far behind `st.front` removes the 10W reuse/fresh double-copy overhead while preserving M2's `direct%` jump and `-518` to `-3,522` `minflt` reduction.
3. **Investigate `pattern-gen` epoch-2 RSS variance:** check whether early `publish_plan` lets racing workers allocate `fallback_buf` or touch more `Slab` frames before epoch 2 triggers.
4. **Run paired D/J qualification on i9:** only after steps 1–2, test `wikidata`, `wikidata-x4`, `c00`, and `c04` on the actual i9 host to replace the VM measurements above.

## Files in This Directory

- `PREDICTIONS.md` — pre-edit frozen decomposition, census table, pricing, and decision rules.
- `c4_fresh_probe.rs`, `ab.py`, `build_corpora.py` — probe harness and corpus builder.
- `baseline-0543.tsv`, `census-0543.tsv` — exact `v0.5.43` VM baseline and Phase-1 byte-lifecycle census.
- `m3_d.tsv`, `m3_j.tsv`, `m3m1_d.tsv`, `m3m1_j.tsv` — ablation tables.
- `m3m1m2_d.tsv`, `m3m1m2_j_wiki.tsv`, `m3m1m2_j_distinct.tsv`, `m3m1m2_d_x4.tsv`, `m3m1m2_j_x4.tsv` — full-stack D/J matrices.
- `guards_d.tsv`, `pattern_gen_10w_recheck.tsv` — width sweep, expansion/small-file/alphabet guards, and RSS recheck.
- `cachegrind-summary.txt` — corrected Cachegrind summary (`Ir`, `I1mr`, `ILmr`, `Dr`, `D1mr`, `DLmr`, `Dw`, `D1mw`, `DLmw`).
