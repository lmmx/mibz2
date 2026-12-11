# T120 Piece-Coded Edges Container Screen (LIMIT 16)

**Verdict: PASS (container screen, AVX2 formation); keep queued behind T116's physical i9 `a`.**
Scalar post-wiring compaction fails the 128 Ir/avoided-fill bar (`200.4–229.3 Ir/miss`), whereas **in-place AVX2 compaction (`piece_ip_avx2`)** and **fused single-pass AVX2/SSE `piece × header7` (`piece_h7_avx2`)** both pass on all 233 Wikidata blocks (`26,567,581` retained visits, `209,691,304` decoded bytes), with 100% bit-exact edge reconstruction, exact 16-segment and assembled block text, and exact bzip2 RLE1 CRC-32 across all 233 blocks and 30 adversarial ASan/UBSan seam configurations.

- **Claim:** `decoder-composition--t120-piece-coded-edges`
- **Mechanism:** `piece-coded-edges-limit16-screen`
- **Source pin:** `origin/master` `47553aa9766e86a82f75856a2488b28165e0ffe0`
- **Frozen protocol:** [`PROTOCOL.md`](PROTOCOL.md)
- **Scope boundary:** Lean C++ container screen at shipped `LIMIT 16` only. No Rust M2 production port and no i9 hardware run (both remain gated on T116's physical i9 `a`).

## 1. Headline Results (233 Wikidata Blocks, `m = 26,567,581`, LIMIT 16)

Compiled with `g++ 13.3 -O3 -march=x86-64-v3`, profiled under Valgrind/Callgrind `3.22.0` (`--cache-sim=yes --D1=32768,8,64 --LL=262144,4,64`, cold 256 KiB L2 before each arm). Raw tables: [`results/callgrind_233.csv`](results/callgrind_233.csv), [`results/verify_233.txt`](results/verify_233.txt).

| Arm | Form `Ir/entry` (vs #3011's 59) | Cold-walk `Ir/visit` | Total `ΔIr` (form+walk) | Total `DLmr` (saved) | Total `DLmr+DLmw` (saved) | **Total `Ir` / `ΔDLmr`** (bar ≤ 128) | **Total `Ir` / `ΔDL`** (bar ≤ 128) | Cold-walk `Ir` / `ΔDLmr` | Payload + rank index (233 blks) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `plain` (32-bit Open) | 0.00 | 28.58 | 0 | 11,803,916 (—) | 15,029,745 (—) | — | — | — | 106.27 MB (4.00 B/row) |
| `header7` (`G=7`, pack+walk) | 32.03 | 36.54 | +1,062.36M | 10,173,483 (−1.63M / −13.8%) | 16,050,346 (+1.02M) | 651.58 | N/A (more misses) | 44.06 | 63.35 MB (2.38 B/row) |
| `piece_sep` (scalar, out-of-place) | 17.62 | 35.86 | +661.69M | 8,731,603 (−3.07M / −26.0%) | 12,935,570 (−2.09M / −13.9%) | 215.37 | 315.97 | 42.11 | 62.41 MB (2.35 B/row) |
| `piece_ip_scalar` (in-place) | 17.64 | 35.86 | +662.11M | 8,726,008 (−3.08M / −26.1%) | 12,142,720 (−2.89M / −19.2%) | 215.12 | 229.34 | 42.11 | 62.41 MB (2.35 B/row) |
| **`piece_ip_avx2` (in-place AVX2)** | **3.96** | **35.86** | **+298.77M** | **8,772,888 (−3.03M / −25.7%)** | **12,208,480 (−2.82M / −18.8%)** | **98.57** | **105.90** | **42.11** | **62.41 MB (2.35 B/row)** |
| `piece_inter_scalar` (16B rank) | 17.61 | 37.88 | +715.05M | 9,179,101 (−2.62M / −22.2%) | 12,626,454 (−2.40M / −16.0%) | 272.42 | 297.53 | 59.74 | 64.07 MB (2.41 B/row) |
| `piece_h7_scalar` (fused scalar) | 31.19 | 46.81 | +1,313.07M | 5,252,009 (−6.55M / −55.5%) | 9,101,598 (−5.93M / −39.4%) | 200.41 | 221.50 | 60.06 | 39.76 MB (1.50 B/row) |
| **`piece_h7_avx2` (fused AVX2/SSE)** | **10.45** | **46.81** | **+761.97M** | **5,301,319 (−6.50M / −55.1%)** | **9,155,520 (−5.87M / −39.1%)** | **117.18** | **129.71** | **60.06** | **39.76 MB (1.50 B/row)** |

### Key Takeaways

1. **Exact calibration against `header7_results.txt`:**
   - `plain`: `759,231,516 Ir`, `27,231,447 D1mr`, `11,803,916 DLmr` vs `header7_results.txt`'s `759,163,844 Ir`, `27,221,936 D1mr`, `11,801,199 DLmr` (0.01–0.03% agreement).
   - `header7` cold walk: `655,373` escapes (`2.47%` of `m`), `63,354,106 B`, `7,003,971 DLmr` vs `header7_results.txt`'s `655,373`, `63.35 MB`, `6,999,924 DLmr` (0.06% agreement).
2. **Formation cost separates passing from failing:**
   - Even scalar piece compaction (`17.64 Ir/entry`) is `3.3×` cheaper than PR #3011's `58.9 Ir/entry`, yet still fails the 128 bar (`215.1 Ir/DLmr`, `229.3 Ir/DL_total`).
   - **In-place AVX2 compaction (`piece_ip_avx2`)** drops formation to **`3.96 Ir/entry`** (`14.9×` cheaper than #3011), eliminating `787K` formation write misses compared to out-of-place `piece_sep` (`DLmw` `3.44M` vs `4.20M`), with zero extra edge-table peak allocation (compacts directly into `edge[0..P-1]` since `p <= x`). It clears 128 on **both** `DLmr` (**`98.57 Ir/miss`**) and `DLmr + DLmw` (**`105.90 Ir/miss`**).
   - **Fused single-pass AVX2/SSE `piece × header7` (`piece_h7_avx2`)** drops formation to **`10.45 Ir/entry`** (`5.6×` cheaper than #3011) by vectorizing 8-wide piece detection into an L1 stack buffer, vectorizing the uniform 7-piece `header7` fast path (`vpackusdw` + single 16B store), and using SSE `pcmpeqw` + early majority exit (`>= 4/7`) on non-uniform groups. It cuts net 256 KiB read misses by **`-55.09%`** (`11.80M -> 5.30M`, `-69.5%` in the walk alone) and total payload+rank index from `106.27 MB` (`456 KB/block`) to **`39.76 MB` (`171 KB/block`, fitting inside 256 KiB L2)**. Its break-even is **`117.18 Ir/DLmr`** (passes `<= 128`) and **`129.71 Ir/DL_total`** (on the 128 boundary when write misses are weighted equally to read stalls).
   - Even with formation-to-walk L2 warmth removed (adding `form_DLmr` to cold-walk `DLmr`), `piece_ip_avx2` stays at **`103.3 Ir/DLmr`** and `piece_h7_avx2` stays at **`119.8 Ir/DLmr`** — both still `<= 128`.
3. **True `piece × header7` escape rate (unmeasured in `cliff.cpp`):**
   - `14,356,590` pieces (`54.04%` of `m` under the source-row tag rule, where anchor predecessors may join pieces).
   - Only `489,346` escapes across all 233 blocks (**`3.41%` of pieces**, max `4,354` in any block, well below the `32,768` 15-bit escape ceiling; zero fallbacks).
   - Table payload without the 12 B/64-row rank index is `34.77 MB` (`2.42 B/piece`, close to `cliff.cpp`'s synthetic `2.38 B/piece` assumption).
4. **Separate 12 B/64-row rank index strictly dominates 16 B interleaved `{bits, count}`:**
   - `piece_ip_scalar` beats `piece_inter_scalar` on both `Ir` (`-3.6%`) and `DLmr` (`-4.9%`, `8.73M` vs `9.18M`). The 4-byte alignment pad inflates the rank index by `+33%` (`21.4 -> 28.5 KB/block`), causing more L1d/L2 evictions than the shared-line lookup saves.
5. **Walk-only cost vs `header7`:**
   - `kernel_piece_ip` (`35.86 Ir/visit`, `+7.28` over `plain`) is slightly **cheaper** in walk instructions than `kernel_header7` (`36.54 Ir/visit`, `+7.96` over `plain`) with nearly identical cold-walk L2 misses (`7.21M` vs `7.00M` `DLmr`; `42.11` vs `44.06` cold-walk `Ir/DLmr`), while its formation is `8×` cheaper (`3.96` vs `32.03 Ir/entry`) and saves `2.82M` net total L2 misses where `header7` pack+walk adds `+1.02M` net total L2 misses.

## 2. Direct Comparison on the 6 Admitted Blocks (vs PR #3011 and PR #3012)

Large block indices `{0, 2, 85, 143, 207, 210}` (`m = 895,391`, `5,399,938` decoded bytes — identical block set, `m`, and `21,687` header7 escapes as PR #3011 and `362,977` 21i packets as PR #3012). Raw table: [`results/callgrind_6.csv`](results/callgrind_6.csv), [`results/overlap_6.txt`](results/overlap_6.txt).

| Arm / Prior Screen (6 admitted blocks) | Form `Ir/entry` | Total `ΔIr` | 256 KiB Misses Saved | `ΔIr` / Saved Miss | Note |
|---|---:|---:|---:|---:|---|
| PR #3011 (`direct-seven-edge-shared-header`) | 58.89 | +59.75M | 144,752–149,209 (LRU) | 400.42–412.75 | STOP (T119) |
| PR #3012 (`route-joining-21i-paid-screen`, opt) | ~44.0* | +49.52M | 204,912 (LRU) | 241.66 | Trade-off; split build 560.97 |
| `piece_ip_scalar` (this screen) | 17.67 | +22.37M | 59,386 `DLmr` / 47,663 `DL` | 376.68 / 469.32 | Scalar formation |
| **`piece_ip_avx2` (this screen)** | **3.96** | **+10.10M** | **58,188 `DLmr` / 45,669 `DL`** | **173.50 / 221.07** | Mean `m = 149K` vs 233-blk `114K` |
| `piece_h7_scalar` (this screen) | 31.26 | +44.41M | 183,294 `DLmr` / 162,134 `DL` | 242.29 / 273.91 | Scalar formation |
| **`piece_h7_avx2` (this screen)** | **10.44** | **+25.77M** | **182,062 `DLmr` / 160,785 `DL`** | **141.57 / 160.31** | **1.5–1.7× better than #3012 on same 6 blocks** |

*\*PR #3012's +39.69M wiring+band+backfill delta over 895,391 entries (`44.3 Ir/entry`) plus +9.83M reader delta = +49.52M total Ir.*

**Why the 6 admitted blocks score higher `Ir/miss` than the 233-block corpus:** the 6 admitted blocks average `m = 149,232` rows/block (`600 KB` plain, `353 KB` piece, `225 KB` piece×header7), sitting further above the 256 KiB L2 cliff than the 233-block mean (`m = 114,024`, `456 KB` plain, `268 KB` piece, `171 KB` piece×header7). Even on those larger blocks, `piece_h7_avx2` (`141.6–160.3 Ir/miss`) beats PR #3012 (`241.66 Ir/fill`) and PR #3011 (`400–413 Ir/fill`) decisively.

## 3. Named-Stream 256 KiB LRU Model & Overlap with T124 (2+1 Sweep)

Cold-per-block 1,024-set, 4-way, 64 B write-allocate LRU (`overlap_model.cpp`), verified to reproduce `cliff.cpp` (`plain` `0.3962` edge / `0.5533` all fills/visit) and `SWEEP.md` (`10,743,414` packets, `5,279,651` 21i build fills) to the exact fill. Raw outputs: [`results/overlap_233.txt`](results/overlap_233.txt), [`results/overlap_6.txt`](results/overlap_6.txt).

### 3.1 Named-Stream 256 KiB Fills (233 Blocks, `m = 26,567,581`)

| Arm | Extra Form Fills* | Walk Edge + Rank Fills | Walk Word + Out Fills | Walk Total | **Net Total (Extra Form + Walk)** | Net Saved vs `plain` |
|---|---:|---:|---:|---:|---:|---:|
| `plain` | 0 | 10,526,044 | 4,174,219 | 14,700,263 | 14,700,263 | — |
| `header7` (pack+walk) | +2,650,604 | 5,804,061 | 4,083,400 | 9,887,461 | 12,538,065 | −2,162,198 (−14.7%) |
| `piece_sep` | +2,636,055 | 6,524,689 | 4,326,650 | 10,851,339 | 13,487,394 | −1,212,869 (−8.3%) |
| `piece_ip` | +1,846,214 | 6,520,704 | 4,326,650 | 10,847,354 | 12,693,568 | −2,006,695 (−13.7%) |
| **`piece_h7`** | **+2,282,233** | **4,383,972** | **4,296,727** | **8,680,699** | **10,962,932** | **−3,737,331 (−25.4%)** |
| `sweep_21i` (T124)* | +1,851,127* | 4,653,000 | 3,825,539 | 8,478,539 | 10,329,666* | −4,370,597 (−29.7%)* |
| `21i + piece` (walk-only ceiling) | *(unpriced)* | 3,343,891 | 3,843,243 | 7,187,134 | *(walk only)* | *(−1.31M walk edge+rank vs 21i)* |

*\*Honest wiring accounting for T124 (`sweep_21i`): `sweep_21i`'s `5,279,651` build fills replace ordinary wiring's `3,428,524` build fills (`SWEEP.md`), so its net extra build delta is `+1,851,127`, whereas post-wiring T120 arms add their full compaction fills on top of ordinary wiring.*

### 3.2 Structural vs Cache-Cliff Overlap Between T120 and T124

1. **96.97% structural alignment on retained rows:** Out of T120's `12,210,991` good gaps (`45.96%` of `m` on 233 blocks):
   - `4,992,014` (`40.88%`) have **both** rows as 2+1 packet cuts;
   - `6,848,974` (`56.09%`) have **both** rows as 2+1 packet interiors;
   - only `370,003` (`3.03%`) cross between a cut and an interior.
2. **2+1 packets stay 36.82% piece-codable even in discovery ID order:** Out of T124's `10,743,414` 2+1 packets, **`3,956,128` (`36.82%`)** are adjacent good packet gaps (`same_codes` AND `next[u] == next[u-1] + 1`), shrinking 2+1 packets from `10.74M` to `6.79M` (`63.18%`). Sorting cuts by rank gives a virtually identical `36.83%` (`3,957,130` gaps): discovery ID order already preserves 99.97% of rank-order piece adjacency because local minima are discovered in increasing rank order.
3. **Strong diminishing returns on the 256 KiB L2 cliff (competing, not additive):**
   - Standalone `piece_h7` removes `6.14M` walk edge+rank fills (`10.53M -> 4.38M`, `-58.3%`); standalone `sweep_21i` removes `5.87M` (`10.53M -> 4.65M`, `-55.8%`).
   - Composing piece coding on top of `sweep_21i` removes only **`1.31M`** additional walk edge+rank fills (`4.65M -> 3.34M`, just 28% of T120's standalone walk saving), which would be largely consumed by its own ~1.3M+ packet compaction fills plus rank-index instructions on every dispatch.
   - **Conclusion:** T120 (`piece_ip_avx2` / `piece_h7_avx2`) and T124 (`2+1` sweep) compete for the same 256 KiB L2 cliff headroom. Between the two, T120 achieves lower total `Ir` per avoided fill (`98.6–129.7` on 233 blocks; `141.6–160.3` on the 6 admitted blocks vs #3012's `241.66`), keeps Open's unchanged 4-lane walk and dictionary, avoids T124's `4m` pending + `8m` packet peak temporary buffers, and adds zero extra edge-table peak memory in `piece_ip_avx2`.

## 4. Exactness, Safety, and Scope Boundaries

- **Bit-exact edge reconstruction:** Every row `0 <= x < m` reconstructed via `(r & ~mask) | ((x + r) & mask)` matches `edge[x]` bit-for-bit across all 233 blocks for every arm (`piece_sep`, `piece_ip`, `piece_ip_avx2`, `piece_inter`, `piece_h7`, `piece_h7_avx2`).
- **Exact text and bzip2 CRC-32:** All 16 anchor segments, assembled block text, and RLE1-decoded bzip2 CRC-32 match `c.crc` on 233/233 Wikidata blocks (`209,691,304` decoded bytes) and 6/6 admitted blocks (`5,399,938` decoded bytes).
- **ASan/UBSan boundary & stress suite (`results/verify_asan_6.txt`):** Passed with zero errors across:
  - exact reciprocal division by 7 verified for all `p < 1,000,000`;
  - synthetic exact `m == 2^bits` (`m = 256`) wrap-around test where `edge[128] == edge[127] + 1` across `f[127] = 255 -> f[128] = 0` and `code` increment, plus anchors at `0, 1, 63, 64, 127, 128, 255`;
  - 30 shifted/adversarial anchor configurations on the 6 admitted blocks (shifts `{-4, -1, 0, +1, +4}`, adjacent anchors at `0, 1`, 64-row boundary anchors at `63, 64`, tail anchor at `m - 1`);
  - forced `piece_h7` escape-capacity overflow returning `false` cleanly on both scalar and AVX2 builders.
- **Explicit exclusions:** Upstream BWT run parsing, endpoint induction, dictionary construction, OutQ16 queue production/consumption (identical across `plain` and all T120 arms), M2 slab assembly / RLE1 / CRC, and heap allocation syscalls. Container Callgrind `Ir` and simulated 256 KiB misses are not elapsed i9 wall-time measurements.

## 5. Decision Informed & Next Step

- **Decision:** Both **`piece_ip_avx2`** (`3.96 Ir/entry` formation; **`98.57 Ir/DLmr`**, **`105.90 Ir/DL_total`**, `-25.7%` net `DLmr`, zero extra edge-table peak allocation) and **`piece_h7_avx2`** (`10.45 Ir/entry` formation; **`117.18 Ir/DLmr`**, **`129.71 Ir/DL_total`**, **`-55.1%` net `DLmr`**, `171 KB/block` mean footprint) **PASS** the T120 container bar (128 `Ir` per avoided 256 KiB fill) and remain worth queueing behind T116's physical i9 `a`.
- **Gate for production work:** Wait for T116's physical i9 `a` (read-miss and write-miss terms). If physical `a` under 7–9 worker contention exceeds `~105–130` Ir-equivalents per avoided 256 KiB read miss, proceed to a Rust M2 port of `piece_ip_avx2` and `piece_h7_avx2` (plus the `LIMIT 16/24/32` re-measurement from `leap-claude.md` §D1). If physical `a` falls well below `~95`, close T120 without porting.

## 6. Reproduction

From the repository root (with Wikidata windows extracted from `origin/bench-data` `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a` to `$WINS_DIR`):

```sh
p=research/composition-probes/t120-piece-coded-edges
g++ -std=c++17 -O3 -march=x86-64-v3 -g -DUSE_CALLGRIND \
  -Idocs/journal/2026-12-08-routing-and-spelling/open_walk_skip \
  -Idocs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/cuts \
  "$p/piece_ir.cpp" -o /tmp/piece_ir_cg
g++ -std=c++17 -O1 -march=x86-64-v3 -g -fsanitize=address,undefined \
  -Idocs/journal/2026-12-08-routing-and-spelling/open_walk_skip \
  -Idocs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/cuts \
  "$p/piece_ir.cpp" -o /tmp/piece_ir_asan

# 1. ASan/UBSan stress suite + 233-block exactness & CRC verification
/tmp/piece_ir_asan --arm all --only-admitted --stress "$WINS_DIR"/w*.bin
/tmp/piece_ir_cg --arm all "$WINS_DIR"/w*.bin

# 2. Callgrind 256 KiB (4-way, 64 B) form+walk and cold walk-only screens
valgrind --tool=callgrind --instr-atstart=no --collect-atstart=no \
  --cache-sim=yes --D1=32768,8,64 --LL=262144,4,64 \
  --toggle-collect=kernel_plain --toggle-collect=run_header7 \
  --toggle-collect=run_piece_sep --toggle-collect=run_piece_ip \
  --toggle-collect=run_piece_ip_avx2 --toggle-collect=run_piece_inter \
  --toggle-collect=run_piece_h7 --toggle-collect=run_piece_h7_avx2 \
  --callgrind-out-file=/tmp/cg233_run.out \
  /tmp/piece_ir_cg --arm all --no-verify "$WINS_DIR"/w*.bin

valgrind --tool=callgrind --instr-atstart=no --collect-atstart=no \
  --cache-sim=yes --D1=32768,8,64 --LL=262144,4,64 \
  --toggle-collect=kernel_plain --toggle-collect=kernel_header7 \
  --toggle-collect=kernel_piece_sep --toggle-collect=kernel_piece_ip \
  --toggle-collect=kernel_piece_inter --toggle-collect=kernel_piece_h7 \
  --callgrind-out-file=/tmp/cg233_walk.out \
  /tmp/piece_ir_cg --arm all --walk-only --no-verify "$WINS_DIR"/w*.bin

# 3. Named-stream 256 KiB LRU model + T124 2+1 sweep overlap audit
python3 -B docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/leap/joint/prepare.py /tmp/leap_inc
g++ -std=c++17 -O3 -march=x86-64-v3 -I/tmp/leap_inc \
  -Idocs/journal/2026-12-08-routing-and-spelling/open_walk_skip \
  -Idocs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/cuts \
  -Idocs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/leap \
  "$p/overlap_model.cpp" -o /tmp/overlap_model
/tmp/overlap_model "$WINS_DIR"/w*.bin
/tmp/overlap_model --only-admitted "$WINS_DIR"/w*.bin
```
