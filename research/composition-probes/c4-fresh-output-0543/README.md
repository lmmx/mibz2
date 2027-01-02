# `c4-fresh-output-0543` — Fresh Whole-Output Elimination Study (v2)

Baseline: `v0.5.43` (`1da4e7955`, `src/` identical to tag `v0.5.43`).
Branch: `research/c4-fresh-output-0543`.
Primary contract: **fresh whole output** (`decode_direct_within(..., usize::MAX, usize::MAX)` / `decode_parallel`, one call per child process, zero reference decode, zero warmup, unmasked `ru_maxrss`).
Explicit control: **reusable output** (`try_decode_into` on a pre-faulted buffer allocated from the standalone reference length).

## Verdict

Ready for **review** as a composable, zero-new-`unsafe` improvement stack (`M3 + M1 + L + Q + full-page spell + P1a`) on `research/c4-fresh-output-0543` — **VM-screened only, no speculative i9 queue.**

- Every `src/` change has **zero new `unsafe`**, **zero rank/chase kernel rewrites**, and **zero pre-touch/prefault repetition**.
- Clean single-fresh-call Cachegrind (`wikidata.bz2`, `1W fresh`, zero reference decode, zero warmup): **`-20,388,213 Ir` (`-0.81%`)** below `v0.5.43` (`stock_d`), `D1mw -161,576`, `__memcpy_avx_unaligned_erms -5,380,359 Ir` (`D1mw -278,609`), `__memset_avx2_unaligned_erms DLmw -13,822` (`-37.6%`).
- Corrected v2 paired D/J screening (`cand_LQP1a / stock`):
  - **Explicit `reuse` control** improved on **every single cell** of `wikidata` (`1, 2, 4, 10, 20W`), `wikidata-x4` (`4, 10W`), `c00` (`4, 10W`), and `c04` (`4, 10W`) in J (**11/11** `< 1.000`, `0.8788–0.9758`), and on **9/11** cells in D (`0.9116–0.9655`; `c00 10W` `1.0155`, `wikidata 10W` `1.0245`).
  - **Primary `fresh` whole output** improved or matched across D and J (**11/11** J primary cells `<= 1.0397`, **7/11** `< 1.000`, with `wikidata 10W J` **`0.9739 [0.9496, 0.9988]`**, `c04 10W J` **`0.9328 [0.8748, 0.9946]`**, `wikidata-x4 4W J` **`0.9728 [0.9624, 0.9833]`**, `c00 4W D` **`0.9222 [0.8871, 0.9588]`**, `wikidata 2W D` **`0.9465 [0.9027, 0.9925]`**).
  - **Peak RSS:** `rssM 0.990x–1.013x` and `rssX 0.970x–1.011x` across all ordinary corpora; `pattern-gen 10W fresh` `rssM 0.972x / rssX 0.994x`; all other synthetic guards `1.000x / 1.000x`.
- Dead-code pruning: after `P1a` (`SPECULATIVE_GAP = 0`) decisively beat `P1b` (`SPECULATIVE_GAP = 1`), the unreachable `capture_from_forward` / `SPECULATIVE_GAP` / `Program::forward` branch was removed (zero behavioral change from the benchmarked `cand_LQP1a` binaries).

> **VM vs i9 boundary:** all timing, fault, RSS, and Cachegrind numbers below come from a 4-vCPU Xeon Linux VM (except the `v0.5.43` physical profile cited from `research/cost-map/calibrations/v0.5.43/calibration.json`). No i9 claim is made and no speculative i9 bench run is queued.

---

## v2 Corrected Harness (`c4_fresh_probe.rs`, `ab.py`)

Fixes the v1 measurement flaws (in-process `mibz2::decode` and multi-call warmup masking `ru_maxrss` and Cachegrind counts):
- `ref FILE`: standalone process running `mibz2::decode(&data)`, printing `<out_len>\t<fnv1a_hex>` once per corpus.
- `fresh FILE WORKERS EXPECT_LEN EXPECT_HASH`: zero reference decode, zero warmup, **one** fresh `decode_direct_within` call per child process; reads `r1.ru_maxrss` before drop/hash (unmasked single-call peak RSS) and verifies digest outside the timed window.
- `public FILE WORKERS EXPECT_LEN EXPECT_HASH`: identical single-call contract calling `mibz2::decode_parallel`.
- `reuse FILE WORKERS ROUNDS WARMUP EXPECT_LEN EXPECT_HASH`: explicit separately labelled reused-storage control (`try_decode_into` on a pre-faulted buffer sized from `EXPECT_LEN`, zero `mibz2::decode` in child).
- `ab.py` reports geometric mean wall ratio (`B / A`), 95% Student-t CI, median wall/user/sys/minflt, **both median (`rssM`) and max (`rssX`)** peak RSS, and fallback counts.

---

## Final Implemented Stack (4 files in `src/`, 0 new `unsafe`)

1. **M3 — Lazy zero-init & no shrink-truncate (`src/open.rs`):**
   - `construct_capped`: demand-zero `vec![0u8; want]` when growing empty `out`; skip shrink-truncating `out` when `out.len() >= want`.
   - `seat_strips`: demand-zero `vec![0u32; need]` when growing empty `self.edges`.
2. **M1 — Forward 2 KiB chase into warm `queues_buf` (`src/open/out_tail_tour.rs`, `src/open.rs`):**
   - `ForwardFrames<'a>` (`CODES = FRAME_CODES = 1024`), `can_forward_frames`, `chase_forward_frames`, and `spell_forward_frames_crc` (16 KiB `CRC_TILE`).
   - Full-page fast path in `spell_forward_frames_crc`: passes the whole `page` (up to `2048 B`) to `spell_program_page` when `end.saturating_sub(d) >= cnt * INLINE`, falling back to `U16_PAGE_BYTES` chunks near block end.
3. **L — Shared bounded leaf copy (`src/open/out_tail_tour.rs`, `spell_program_page`):**
   - Replaces dynamic `copy_from_slice` on `ChunkHit::Long` and tail `LONG` words with `copy_long_slice` (inlined for `>= 16 B`), and uses fixed 16 B `INLINE` copy in the tail loop when `dst_len.saturating_sub(d) >= INLINE`.
4. **Q — Cold tail outline (`src/open/out_tail_tour.rs`, `write_u16_slice_le`):**
   - Marks `write_u16_slice_le` as `#[cold] #[inline(never)]` so LLVM stops merging `ForwardFrames`'s hot 64 B quantum flush (`write_u16_quantum32_fast`) into a dynamic `call *memcpy@GLIBC_2.14` (`objdump` confirmed 0 `memcpy` calls in the flush loop across `Back`, `BackDirect`, `ForwardFrames`, and `Frames`; only the cold `write_u16_slice_le` and exit `0x300` copy remain).
5. **P1a — Zero-double-copy frontier-aware pending capture (`src/placed/contiguous.rs`, `src/open/out_tail_tour/program.rs`, `src/open.rs`):**
   - Single-lock `PublishResult::{Claimed(&mut [u8]), Ahead, Cancelled}` via `Pool::publish_or_claim` advancing `st.front` into `st.carved` right after `Program::edit`.
   - `Claimed(dst)`: chases forward into warm `queues_buf`, releases `lent`, and spells directly via `spell_forward_frames_crc` (zero `Slab` frames, zero copy, 1 lock).
   - `Ahead`: releases `queues_buf` immediately, chases directly into `tape` (`tape_in` / `tape_back` — **zero `queues_buf -> tape` memcpy**), then checks `take_carved()` so blocks whose frontier caught up still finish on the same core (releasing frames immediately via `Shelf::release_tape` and calling `Program::record_direct_after_tape()`).

---

## Clean Single-Fresh-Call Cachegrind (`cachegrind-v2-summary.txt`)

`wikidata.bz2`, `1W fresh`, 0 reference decode, 0 warmup, `--cache-sim=yes`.

| Binary | `Ir` | `ΔIr` vs `stock_d` | `D1mr` | `D1mw` | `DLmw` | `__memcpy` `Ir` (`D1mw`) | `__memset` `DLmw` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `stock_d` | 2,526,819,495 | +0 | 40,940,490 | 13,055,449 | 3,387,352 | 351,209,153 (541,698) | 36,724 |
| `stock_L_d` | 2,524,589,833 | −2,229,662 | 40,941,978 | 13,056,000 | 3,387,418 | 347,882,808 (520,406) | 36,724 |
| `cand_d` (`b6a1e004`) | 2,524,028,058 | −2,791,437 | 40,564,231 | 12,867,218 | 3,392,544 | 357,144,149 (1,347,007) | 22,902 |
| `cand_L_d` | 2,523,303,136 | −3,516,359 | 40,567,359 | 12,865,833 | 3,392,707 | 355,586,818 (1,336,501) | 22,903 |
| `cand_LQ_d` | 2,517,406,110 | −9,413,385 | 40,573,239 | 12,854,442 | 3,392,704 | 345,828,795 (262,551) | 22,903 |
| `cand_LQP1a_d` | **2,506,431,282** | **−20,388,213** | 40,981,295 | **12,893,873** | 3,392,704 | **345,828,794 (263,089)** | **22,902** |

Key counter findings:
- **`L` isolated on stock (`stock_L_d` vs `stock_d`):** `−2,229,662 Ir` (`__memcpy −3,326,345 Ir`).
- **`L` isolated on candidate (`cand_L_d` vs `cand_d`):** `−724,922 Ir` (`__memcpy −1,557,331 Ir`).
- **`Q` (`cand_LQ_d` vs `cand_L_d`):** `−5,897,026 Ir` (`__memcpy −9,758,023 Ir`, `D1mw 1,336,501 → 262,551`).
- **Full-page `spell_forward_frames_crc` (`cand_LQP1a_d` vs `cand_LQ_d`):** `−10,974,828 Ir` (`spell_forward_frames_crc` `5.44M → 2.77M`, `spell_program_page` `10.24M → 5.50M`, `spell_inline_long_avx2` `379.46M → 376.69M`). Trade-off: `clmul_update` `D1mr` rose `+394,227` (`2.00M → 2.40M`) because a full 2 KiB frame can overshoot the 16 KiB `CRC_TILE` before folding.
- **Unavoidable `dst` cold write-allocate transfer:** `DLmw` is flat (`+0.16%`) because `BackDirect` (`829,369`) moved 1-to-1 into `spell_inline_long_avx2` (`+838,594`). `evacuate_to_edges_u16_with::<512>`, `spell_evac_u16_crc`, and `spell_direct_crc` dropped to `0`.

---

## Ablation Tables (v2 Corrected Harness)

### Shared leaf `L` on stock (`stock_L / stock`, `10` rounds)

| Corpus | W | D `fresh` | D `reuse` | J `fresh` | J `reuse` |
|---|---:|---|---|---|---|
| `wikidata` | 4 | 0.9965 [0.8867, 1.1200] | 1.0423 [0.9637, 1.1274] | 0.9549 [0.8783, 1.0381] | 0.9864 [0.9306, 1.0456] |
| `wikidata` | 10 | 0.9784 [0.8693, 1.1013] | 0.9871 [0.9457, 1.0303] | 0.9248 [0.8475, 1.0092] | 0.9740 [0.9078, 1.0450] |
| `c04` | 4 | 0.9674 [0.9091, 1.0295] | **0.9320 [0.8854, 0.9810]** | 1.0184 [0.9619, 1.0782] | 0.9666 [0.8801, 1.0615] |
| `c04` | 10 | 0.9996 [0.9192, 1.0871] | 0.9792 [0.9221, 1.0398] | 1.0221 [0.9594, 1.0888] | 1.0330 [0.9490, 1.1244] |

### Shared leaf `L` on candidate (`cand_L / cand`, D `10` rounds / J `8` rounds)

| Corpus | W | D `fresh` | D `reuse` | J `fresh` | J `reuse` |
|---|---:|---|---|---|---|
| `wikidata` | 4 | 1.0207 [0.9636, 1.0812] | 0.9809 [0.9236, 1.0419] | 0.9889 [0.9124, 1.0718] | 1.0287 [0.9464, 1.1183] |
| `wikidata` | 10 | 0.9739 [0.9288, 1.0211] | 1.0349 [1.0044, 1.0663] | 0.9361 [0.8723, 1.0046] | 1.0435 [0.9514, 1.1445] |
| `c04` | 4 | 1.0101 [0.9506, 1.0733] | 0.9538 [0.9090, 1.0008] | 0.9233 [0.8382, 1.0169] | 1.0090 [0.9529, 1.0684] |
| `c04` | 10 | 1.0172 [0.9720, 1.0646] | 1.0136 [0.9443, 1.0879] | 0.9601 [0.9117, 1.0110] | 0.9798 [0.9301, 1.0322] |

### Phase-2 Pending-Capture Diagnostic (`pending-diag-cand_LQ.tsv`, preserved negative finding)

| Corpus | W | Mode | `pre_hit` | `gap=1` hit/miss | `gap>=4` hit/miss | `capture_from_forward` copy |
|---|---:|---|---:|---:|---:|---:|
| `wikidata` | 4 | fresh | 177/232 (76.3%) | 3/4 | 6/16 | 12.20 MB (36 blocks) |
| `wikidata` | 10 | fresh | 44/232 (19.0%) | 0/2 | 7/168 | **59.73 MB (178 blocks)** |
| `wikidata` | 10 | reuse | 40/232 (17.2%) | 0/0 | 11/166 | **60.35 MB (180 blocks)** |
| `c00` | 4 | fresh | 214/340 (62.9%) | 22/13 | 4/56 | 49.98 MB (95 blocks) |
| `c00` | 10 | fresh | 58/340 (17.1%) | 0/4 | 16/242 | **137.77 MB (264 blocks)** |
| `c00` | 10 | reuse | 39/340 (11.5%) | 1/8 | 11/267 | **150.79 MB (288 blocks)** |
| `c04` | 4 | fresh | 271/373 (72.7%) | 18/25 | 3/14 | 32.88 MB (66 blocks) |
| `c04` | 10 | fresh | 119/373 (31.9%) | 6/17 | 23/160 | **107.80 MB (214 blocks)** |
| `c04` | 10 | reuse | 84/373 (22.5%) | 3/16 | 30/209 | **128.34 MB (255 blocks)** |

`pattern-gen`: `0` Open blocks (`fallback=0` on every corpus). Because `cand_LQ` copied 60–151 MB at 10W (with `wikidata 10W reuse J` `1.0404 [0.9942, 1.0887]`), `cand_LQ` was superseded by `P1a`.

### `P1b` (`SPECULATIVE_GAP = 1`, preserved negative arm) vs `P1a` (`SPECULATIVE_GAP = 0`, `8` rounds)

`P1b / P1a` (>1.000 means `P1a` wins):
- D `fresh`: `wikidata 4W` `0.9734`, `10W` `1.0326`; `c00 4W` `0.9739`, `10W` **`1.0708 [1.0030, 1.1432]`**; `c04 4W` `1.0454 [0.9910, 1.1029]`, `10W` `1.0362 [0.9908, 1.0836]`.
- J `fresh`: `wikidata 4W` `1.0104`, `10W` `0.9968`; `c00 4W` **`1.0943 [1.0238, 1.1696]`**, `10W` `0.9745`; `c04 4W` `0.9961`, `10W` `0.9985`.
- J `reuse`: `c04 10W` **`1.0802 [1.0250, 1.1384]`**; D `reuse`: `c00 4W` **`0.9222 [0.8870, 0.9588]`** (only cell favoring `P1b`).

`P1a` won overall across `fresh` and `10W`; `P1b` and `capture_from_forward` were removed from `src/`.

---

## Final Screening Matrix: `cand_LQP1a / stock` (v2 Corrected Harness)

### Primary — Fresh Whole Output (`1` call/child, `0` ref, `0` warmup)

| Corpus | W | D ratio [95% CI] | D flt | D rssM / rssX | J ratio [95% CI] | J flt | J rssM / rssX |
|---|---:|---|---:|---|---|---:|---|
| `wikidata` | 1 | 0.9936 [0.9471, 1.0424] | 52,315 → 52,177 | 0.997× / 0.997× | 0.9547 [0.8804, 1.0354] | 52,317 → 52,178 | 0.997× / 0.997× |
| `wikidata` | 2 | **0.9465 [0.9027, 0.9925]** | 53,283 → 53,182 | 0.998× / 1.000× | 0.9911 [0.8666, 1.1334] | 53,188 → 53,192 | 1.000× / 0.999× |
| `wikidata` | 4 | 0.9595 [0.8593, 1.0714] | 55,190 → 55,090 | 0.999× / 1.000× | 1.0157 [0.9418, 1.0954] | 54,914 → 54,763 | 0.998× / 0.997× |
| `wikidata` | 10 | 1.0198 [0.9590, 1.0845] | 60,630 → 60,395 | 0.996× / 0.995× | **0.9739 [0.9496, 0.9988]** | 60,748 → 60,530 | 0.997× / 0.996× |
| `wikidata` | 20 | 1.0043 [0.8311, 1.2137] | 60,790 → 60,412 | 0.994× / 0.998× | 0.9924 [0.9420, 1.0454] | 60,650 → 60,454 | 0.996× / 1.000× |
| `wikidata-x4` | 4 | 0.9902 [0.8516, 1.1514] | 209,812 → 209,614 | 0.999× / 0.998× | **0.9728 [0.9624, 0.9833]** | 209,822 → 209,400 | 0.998× / 0.998× |
| `wikidata-x4` | 10 | 0.9805 [0.8808, 1.0915] | 216,512 → 215,988 | 0.998× / 0.997× | 1.0397 [0.8999, 1.2013] | 216,650 → 216,174 | 0.998× / 0.998× |
| `c00` | 4 | **0.9222 [0.8871, 0.9588]** | 94,799 → 94,619 | 0.998× / 0.998× | 0.9737 [0.9331, 1.0160] | 94,722 → 94,584 | 0.998× / 0.997× |
| `c00` | 10 | 1.0292 [0.9555, 1.1085] | 110,540 → 110,800 | 1.002× / 1.002× | 0.9982 [0.9339, 1.0670] | 110,740 → 110,446 | 0.998× / 0.996× |
| `c04` | 4 | 0.9955 [0.9407, 1.0534] | 86,036 → 85,938 | 0.999× / 0.999× | 0.9598 [0.9053, 1.0176] | 86,015 → 85,782 | 0.998× / 1.002× |
| `c04` | 10 | 1.0016 [0.9763, 1.0275] | 93,204 → 93,692 | 1.005× / 0.999× | **0.9328 [0.8748, 0.9946]** | 93,412 → 93,018 | 0.996× / 0.997× |

### Explicit Control — Reusable Output (`3` inner, `1` warmup)

| Corpus | W | D ratio [95% CI] | D flt | D rssM / rssX | J ratio [95% CI] | J flt | J rssM / rssX |
|---|---:|---|---:|---|---|---:|---|
| `wikidata` | 1 | **0.9345 [0.8919, 0.9792]** | 953 → 630 | 1.001× / 1.002× | **0.9273 [0.8765, 0.9810]** | 953 → 630 | 1.001× / 1.001× |
| `wikidata` | 2 | **0.9255 [0.8753, 0.9785]** | 2,038 → 2,348 | 0.994× / 0.970× | 0.9582 [0.8923, 1.0290] | 1,991 → 1,634 | 0.997× / 1.000× |
| `wikidata` | 4 | **0.9347 [0.8876, 0.9844]** | 2,750 → 3,046 | 1.013× / 0.997× | **0.8966 [0.8466, 0.9496]** | 3,208 → 3,258 | 0.990× / 0.998× |
| `wikidata` | 10 | 1.0245 [0.9001, 1.1661] | 9,086 → 8,830 | 1.004× / 1.009× | 0.9758 [0.9255, 1.0289] | 9,291 → 8,710 | 0.999× / 0.994× |
| `wikidata` | 20 | 0.9646 [0.8910, 1.0442] | 8,818 → 8,782 | 0.995× / 0.992× | 0.9677 [0.8515, 1.0999] | 8,648 → 8,742 | 1.010× / 1.006× |
| `wikidata-x4` | 4 | 0.9558 [0.8852, 1.0319] | 3,700 → 3,387 | 1.002× / 1.001× | 0.9052 [0.8112, 1.0099] | 3,077 → 3,013 | 1.000× / 0.994× |
| `wikidata-x4` | 10 | 0.9498 [0.8872, 1.0169] | 11,544 → 11,510 | 0.996× / 0.997× | **0.9418 [0.8993, 0.9863]** | 11,193 → 11,813 | 1.003× / 1.002× |
| `c00` | 4 | 0.9511 [0.8790, 1.0292] | 8,591 → 8,602 | 1.000× / 0.991× | 0.9355 [0.8688, 1.0074] | 7,164 → 7,783 | 0.997× / 1.011× |
| `c00` | 10 | 1.0155 [0.9671, 1.0663] | 22,258 → 19,734 | 0.995× / 0.988× | 0.9394 [0.8671, 1.0179] | 17,568 → 16,464 | 1.005× / 0.998× |
| `c04` | 4 | 0.9116 [0.8280, 1.0036] | 2,965 → 2,387 | 0.995× / 1.003× | **0.8788 [0.8138, 0.9489]** | 3,152 → 3,532 | 1.003× / 1.001× |
| `c04` | 10 | 0.9655 [0.9199, 1.0134] | 11,574 → 10,560 | 0.992× / 1.002× | 0.9475 [0.8907, 1.0080] | 11,948 → 11,092 | 0.994× / 0.988× |

---

## Guards, Public API, Memory Limits & Tests

- **Diverse guards (`screen_v2_guards_d.tsv`, `6` rounds):** `runs`, `onebyte`, `pattern-gen`, `small-54k`, `tiny-1k`, `empty`, `multi`, `all256` — exact hash match on every run, `fb 0/0` (`empty` `6/6` matching stock). `pattern-gen 10W fresh`: `1.0314 [0.9480, 1.1221]`, **`rssM 0.972× / rssX 0.994×`** (`flt 4,790 → 4,632`). All small/expansion/alphabet guards: `rssM 1.000× / rssX 1.000×`.
- **Public API (`screen_v2_public_d.tsv`, `decode_parallel`, 4W, `4` rounds):** `wikidata`, `c04`, `small-54k`, `runs`, `pattern-gen`, `all256` — exact hash match, `fb 0/0`.
- **Memory limit (`screen_v2_ulimit.tsv`, `ulimit -v 131072`, `fresh`, 4W):** `small-54k` (`4,404 KB`), `runs` (`7,208 KB`), `all256` (`6,892 KB`) — all passed, `fb=0`, exact hash match.
- **Zero new `unsafe` vs `v0.5.43` (`1da4e7955`):** `git diff 1da4e7955 -- src/ | grep -E "^\+.*unsafe"` is empty.
- **Tests (pre-pruning full suite):** `cargo test --lib` (`414 passed, 0 failed, 7 ignored`), `cargo test --features pooled-division --lib -- placed` (`48 passed, 0 failed`), `cargo test --test decode` (`14 passed, 0 failed`), `cargo test --test in_place` (`7 passed, 0 failed`). Post-pruning checks (`open::`, `placed`, `pooled-division`, `decode`, `in_place`, `clippy --lib -- -D warnings`) re-run and passed.

## Files in This Directory

- `PREDICTIONS.md` — frozen `v0.5.43` decomposition, census, pricing, and decision rules.
- `c4_fresh_probe.rs`, `ab.py`, `build_corpora.py` — v2 corrected harness and corpus builder.
- `baseline-0543.tsv`, `census-0543.tsv` — v1 baseline and Phase-1 census.
- `m3_*.tsv`, `m3m1_*.tsv`, `m3m1m2_*.tsv`, `guards_d.tsv`, `pattern_gen_10w_recheck.tsv`, `cachegrind-summary.txt` — preserved v1 records from `b6a1e004`.
- `cachegrind-v2-summary.txt` — clean single-fresh-call Cachegrind across `stock_d`, `stock_L_d`, `cand_d`, `cand_L_d`, `cand_LQ_d`, `cand_LQP1a_d`.
- `ablate_stock_L_{d,j}.tsv`, `ablate_cand_L_{d,j}.tsv`, `ablate_cand_LQ_{d,j}.tsv` — Phase-1 v2 ablations.
- `pending-diag-cand_LQ.tsv`, `ablate_cand_LQP1a_{d,j}.tsv`, `ablate_P1b_vs_P1a_{d,j}.tsv` — Phase-2 diagnostic & ablations (including preserved `P1b` negative arm).
- `screen_v2_widths_{d,j}.tsv`, `screen_v2_x4_{d,j}.tsv`, `screen_v2_guards_d.tsv`, `screen_v2_public_d.tsv`, `screen_v2_ulimit.tsv` — final v2 screening & guard tables.
