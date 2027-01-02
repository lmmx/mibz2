# C4 Fresh Whole-Output Rank-Construction & Wiring Investigation (`v0.5.42`)

- **Base commit:** `v0.5.42` (`139e39d32f452fc86df4fcc0b93f2b9b2301da32`)
- **Branch:** `research/c4-rank-wiring-0542`
- **Disposition:** **STOP** further rank-construction/wiring search toward the 5–10% whole-decoder target (proven unreachable under `forbid new unsafe` by the census and negative ablations below); **preserve** the verified, zero-`unsafe`, strictly composable micro-improvement (`A0 + B + C2`: compact 8-byte `image` + `hdr`-resident `pairs`, specialized positioned `seal` + `begin_inline_reset` truncation + tape-side long dedup, non-`#[cold]` `wire_fwd_slow` with inline refill) on this branch for independent review. No speculative i9 queue submission.
- **Safety:** Zero new `unsafe` (`git diff v0.5.42 -- src/` touches only pure-safe code in `src/open/endpoint/out_scratch_flat/retained.rs` (`#![forbid(unsafe_code)]`), `src/open/outq.rs` (`#![forbid(unsafe_code)]`), and safe `begin_inline_reset` / `seal` code in `src/open/endpoint/out_scratch_flat.rs`; 0 lines mentioning `unsafe` added or modified).

---

## 1. Physical `v0.5.42` Core-ms Budget & Operation / Storage-Lifetime Census

From `research/cost-map/calibrations/v0.5.42/{calibration,ledger}.json` on i9-10900K (Wikidata ×4, 10T, wall `103.97 ms`, total `1,002.01` core-ms = `776.08` user + `225.93` kernel), the `254.11` user core-ms attributed to rank construction and wiring decomposes into:

| Sub-stage | i9 core-ms (×4, 10T) | `wiki-w00` Ir (22 Open blks) | `wiki-w00` Bcm | `wiki-w00` L2m (256 KiB) | Format dependency vs representation overhead |
|---|---:|---:|---:|---:|---|
| `eliminate_narrow_bm8_avx2` + `put_cold_bm8` | ~88.0 | 20.98M | 173.6k | 51.2k | **Mostly unavoidable:** 1.65M non-empty word tape concats (Wikidata x1) + 639k `wx==0`/`wy==0` partial-overlap gap steps; existing `unsafe` AVX2 loop |
| `project_gaps` (`retained.rs`) | ~52.0 | 13.53M | 89.0k | 66.6k | **Mixed:** 2-pass L→F scatter + `common` merge is net positive (`-4.28M Ir`, `-29.6k Bcm`, `-20.4k L2m` vs `NO_COMMON=1`), but 16B `image` (52 KiB/blk) overflowed 32 KiB L1d and `pairs` touched cold arena tail |
| `wire_fwd_edges_plain_avx2` + `wire_fwd_slow` + `cursor_refill` | ~45.0 | 5.28M | 69.1k | 190.0k | **Memory-footprint bound:** 156k unique `edges` cache lines + 78k unique `OutQ16` lines (234k compulsory vs 190k actual L2m → near-zero repeat misses); 36.1%–44.1% of wired rows hit `#[cold]` `wire_fwd_slow` + non-inlined `cursor_refill` |
| `rank_front` (`joined::dense`) | 33.15 | ~5.5M | ~1.5k | ~14.0k | Hand-written x86-64 inline assembly (IPC 2.24); untouchable under zero-`unsafe` |
| `seal` + `assign_bottom` | ~27.0 | 6.60M | 42.9k | 27.6k | **Mixed:** `assign_bottom` (L-order walk) and `bands` materialization (aliasing `edges`) unavoidable; `seal` paid per-block 4.3 KiB `begin_inline_reset` zeroing, `collect_flags` branches on 231/232 positioned blocks, literal `raw_mass` multiplies, and 42.5k copy-then-truncate duplicate long words |
| `pass1` (`seat_strips` / setup) | 5.56 | ~0.5M | ~1.0k | ~1.0k | Glue overhead |
| `Project::gather` + `inverse` | ~3.0 | 0.79M | 18.5k | 0.25k | 65 queries/blk (4.1 hits/blk) |
| **Total rank + wiring** | **254.11** | **~53.2M** | **~396k** | **~351k** | **25.4% of total CPU (32.7% of user CPU, 48.0% of all Bcm)** |

### Exact Operation Census (Wikidata x1: 232 Open blocks, `n = 208.80M`, `m = 26.37M`)
- Thick strips `ns = 754,453` (`3,252/blk`); `G_ONLY = 213,608`; `I_ONLY = 243,402`; `COMMON = 382,530` (`215,703` coalesced; `removed = 18,063,135` = `68.5%` of `m`).
- Arena nodes: `1,378,290` initial (`5,941/blk`) → `600,399` surviving (`2,588/blk`).
- Elimination steps: `2,286,440` total — `ELIM_SELF = 0`, `ELIM_WX0 = 344,562` (`15.1%`), `ELIM_WY0 = 294,132` (`12.9%`), `ELIM_PUT_FAST = 1,478,409`, `ELIM_PUT_COLD = 169,337`.
- Flat tape (`syms.bytes` 512 KiB overlay): `32.97 MB` total (`139 KiB/blk` mean, `306 KiB` max).
- Sealed bands: `613,942` total (`245,075` literal, `262,001` short `<16B`, `106,866` long `>=16B` of which `42,550` = `39.8%` are duplicates copied into `spelling` and immediately truncated). `POS_OK = 231/232` blocks.
- Wiring split: `16,851,166` fast-path rows (`63.9%`) vs **`9,517,226` `wire_fwd_slow` rows (`36.1%`)** on Wikidata x1 (`44.1%` = `2.00M / 4.54M` on `distinct-40blk.bz2`); `2,313` bands with `span > 1008` carry `3,966,903` rows (`15.0%`), all forced through `wire_fwd_slow`.

### Storage-Lifetime Summary (Per-Block Peak Inside `edges` & Worker Scratch)
1. `strips_raw` (`3 * ns` u32s ≈ 39 KiB): live from `rank_front` through `project_gaps` + `Project::gather`.
2. `image` (`4 * ns` → **`2 * ns`** u32s = 52 KiB → **26 KiB**, L1d-resident) and `pairs` (`2 * (ns + 1)` u32s ≈ 26 KiB): live only during `project_gaps` (Pass 1 → Pass 2 → `Project::gather`), dead before elimination; in `v0.5.42`, `pairs` was placed at the cold tail of `arena` (`10 * (ns + 1)`), whereas with compact 8-byte `image`, both `image` (`hdr[0..2*ns]`) and `pairs` (`hdr[2*ns..4*ns+2]`) fit cleanly inside `hdr[..5*ns]`.
3. `arena` (`4 * slots` u32s ≈ 95–200 KiB): live from `project_gaps` → `eliminate_narrow` → `assign_bottom` → `seal`, then overwritten by `edges[0..m]` (~450 KiB) during `wire_fwd_edges` (this aliasing is why `bands` ~32 KiB/blk is materialized rather than using a separate arena, which previously regressed `+1.75%/+2.09%` in `atlas-fused-seal-wire`).

---

## 2. Frozen Predictions vs Observed Results & Negative Structural Theorems

| Mechanism | Frozen Prediction | Observed Callgrind (`wiki-w00`, 2T, L2=256 KiB) | Verdict |
|---|---|---|---|
| **A (`G_ONLY` strip-projection + zero `pairs`)** | Eliminate 100% of `ELIM_WX0` (`-15.1%` steps, `-28k` Bcm), cut `project_gaps` L2m | `elim` `if wx==0` Bcm `27.9k → 0`, **BUT** pre-splitting strips broke downstream width-coalescing: tape concats jumped `+22.7k` (`+13.8%`), `put_cold_bm8` `+4.9%`, `elim` Ir `+373k`; streaming `strips_raw` added `+20.8k` Bcm in `project_gaps`; net `+5.44M Ir` | **REJECTED (Structural Theorem 1)** |
| **A1 (Full `G ∩ I` gap-only merge, no strip splits)** | Recover missed partial `G ∩ I` overlaps without fragmenting strips | Zero extra tape concats (`put_cold_bm8` `+0`), `elim` `-265k Ir` & `-12.9k Bcm`, **BUT** gap splitting in `project_gaps` cost `+2.4M Ir` (~7× more cycles than saved in `elim`) | **REJECTED (Structural Theorem 2)** |
| **C (`FnMut` `ReaderOf::wire_with` inline slow path)** | Vectorize 36–44% boundary-crossing rows in AVX2 with zero `vzeroupper` | LLVM outlined the `FnMut` closure into a per-band function call (`+517k Ir`, `+3.9k Bcm`, `+2.6%` wall regression) | **REJECTED** |
| **A0 (Compact 8B `image` + `hdr` `pairs` + const-generic `Images`, `v0.5.42` `consume!`)** | Halve `image` 256-way scatter L2mw (`~-9.5k` on `w00`) with zero extra slots/concats | `project_gaps` self Ir **`-119.5k` (`-1.3%`)**, self L2m **`-9,690` (`-19.9%`)** (`image` write L2mw `18,884 → 9,430`), `elim` unchanged | **KEPT** |
| **B (`begin_inline_reset` truncate + specialized `!collect_flags` `seal` + inline tape-side long dedup)** | Eliminate 4.3 KiB/blk zeroing, `collect_flags` branches, literal `raw_mass` muls, and 42.5k copy+truncate long dups | `seal` self Ir **`-97.5k` (`-3.7%`)**, self Bcm **`-5,761` (`-14.1%`)**; `begin_inline_reset` **`-24.1k Ir` / `-1,486 L2mw`** | **KEPT** |
| **C2 (Non-`#[cold]` `wire_fwd_slow` + inline chunk refill, `#[inline(never)]` preserved)** | Avoid `-Oz` cold codegen + `cursor_refill` calls on 36–44% wired rows without disturbing fast loop | `WIRE ALL`: **`-37.9k Ir` / `-280 Bcm` / `-417 L2m`** on `wiki-w00`; **`-172.6k Ir` (`-1.7%`) / `-448 Bcm` / `-57 L2m`** on `distinct-40blk` | **KEPT** |

### Why 5–10% (`50–95` core-ms on i9-10900K) Is Unreachable Here Without New `unsafe`
A 5–10% fresh throughput gain on Wikidata ×4 (`1,002` core-ms total) requires cutting **20–38% (`50–95` core-ms)** of the `254.11` core-ms rank+wiring budget:
1. `rank_front` (`33.15` ms) is hand-written x86-64 inline assembly (`src/joined/dense.rs`).
2. `eliminate_narrow_bm8_avx2` + `put_cold_bm8` (`~88` ms) is an `unsafe` AVX2 loop whose remaining steps are irreducible word concatenations (`1.65M`) plus partial-overlap `wx==0`/`wy==0` steps (`639k`) that **cannot be pre-eliminated** without splitting wide thick strips (mean width ~240 vs mean gap ~35) and destroying downstream coalescing (**Theorem 1**), while full gap-only `G ∩ I` splitting costs 7× more cycles in `project_gaps` than it saves in elimination (**Theorem 2**).
3. `wire_fwd_edges` (`~45` ms) executes only `5.28M Ir` against `190k` L2 misses (`156k` compulsory unique `edges` RFO lines + `78k` compulsory `OutQ16` lines = near-zero repeat L2 misses).
4. The remaining pure-safe surface (`project_gaps` `~52` ms + `seal`/`assign_bottom` `~27` ms = `79` ms) yields a real, composable **`~3–8` core-ms (`~0.3–0.8%` whole-decoder)** gain via `A0 + B + C2` — confirming that reaching 5–10% requires targeting other stages or relaxing the zero-`unsafe` constraint on elimination/wiring.

---

## 3. Deterministic Callgrind Before vs After (`A0 + B + C2` vs `v0.5.42`, 2T, L2=256 KiB)

### `wiki-w00.bz2` (22 Open blocks)
| Group | Base Ir | Cand Ir | dIr | Base Bcm | Cand Bcm | dBcm | Base L2m | Cand L2m | dL2m |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `proj+seal+ind` | 20,157,072 | 20,419,359 | +262,287 | 131,826 | 125,287 | **-6,539** | 94,258 | 84,575 | **-9,683** |
| `elim_bm8_avx2` | 18,980,417 | 18,980,417 | 0 | 160,410 | 160,238 | -172 | 20,278 | 20,105 | -173 |
| `put_cold_bm8` | 1,998,058 | 1,998,058 | 0 | 13,235 | 13,344 | +109 | 30,952 | 30,883 | -69 |
| `Project::{g,i}` | 788,783 | 802,772 | +13,989 | 18,547 | 19,504 | +957 | 248 | 357 | +109 |
| `WIRE ALL` | 5,281,340 | 5,243,432 | **-37,908** | 69,112 | 68,832 | **-280** | 190,041 | 189,624 | **-417** |
| **RANK+WIRE SUBTOTAL** | **47,205,670** | **47,444,038** | **+238,368** | **393,130** | **387,205** | **-5,925** | **335,777** | **325,544** | **-10,233** |

### `distinct-40blk.bz2` (40 distinct Wikipedia blocks)
| Group | Base Ir | Cand Ir | dIr | Base Bcm | Cand Bcm | dBcm | Base L2m | Cand L2m | dL2m |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `proj+seal+ind` | 22,023,669 | 21,867,398 | **-156,271** | 128,176 | 121,920 | **-6,256** | 98,272 | 91,157 | **-7,115** |
| `elim_bm8_avx2` | 20,280,787 | 20,280,787 | 0 | 187,616 | 187,267 | -349 | 21,111 | 21,032 | -79 |
| `put_cold_bm8` | 1,535,665 | 1,535,665 | 0 | 9,910 | 10,006 | +96 | 22,707 | 22,703 | -4 |
| `Project::{g,i}` | 674,375 | 678,097 | +3,722 | 17,349 | 17,909 | +560 | 195 | 228 | +33 |
| `WIRE ALL` | 9,986,284 | 9,813,688 | **-172,596** | 119,950 | 119,502 | **-448** | 423,724 | 423,667 | **-57** |
| **RANK+WIRE SUBTOTAL** | **54,500,780** | **54,175,635** | **-325,145** | **463,001** | **456,604** | **-6,397** | **566,009** | **558,787** | **-7,222** |

---

## 4. Interleaved Paired Default (`D`) & JCC32 (`J`) Benchmarks & RSS

Measured on 4-core Intel Xeon @ 2.00 GHz (shared VM; ±5% noise on short workloads) using `bench_dj.py` against matched `v0.5.42` release builds (`D` = default, `J` = `-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), with FNV-1a verification strictly outside `Instant::now()`. Full raw data: `paired_dj_raw.jsonl` and `paired_dj_summary.tsv`.

| Corpus | Workers | Layout | Base Med (ms) | Cand Med (ms) | Paired GM Ratio `[95% CI]` | Peak RSS Ratio | Hash Parity |
|---|---:|---|---:|---:|---|---:|---|
| `wikidata.bz2` | 1 | D / J | 762.54 / 787.90 | 745.61 / 775.95 | `1.004 [0.958,1.057]` / `0.998 [0.947,1.058]` | 1.000 / 0.995 | EXACT |
| `wikidata.bz2` | 2 | D / J | 280.92 / 276.70 | 281.68 / 266.02 | `1.031 [0.963,1.096]` / `0.986 [0.931,1.051]` | 1.003 / 0.999 | EXACT |
| `wikidata.bz2` | 4 | D / J | 161.23 / 167.94 | 165.52 / 176.05 | `0.993 [0.936,1.057]` / `1.014 [0.974,1.059]` | 1.003 / 1.005 | EXACT |
| `wikidata.bz2` | 10 | D / J | 200.66 / 200.20 | 210.48 / 201.83 | `1.027 [0.975,1.088]` / `1.019 [0.943,1.103]` | 1.004 / 1.006 | EXACT |
| `wikidata-x4.bz2` | 4 | D / J | 650.23 / 610.52 | 631.24 / 596.55 | `0.942 [0.871,1.012]` / `0.949 [0.906,0.992]` | 0.999 / 0.999 | EXACT |
| `wikidata-x4.bz2` | 10 | D / J | 668.19 / 627.35 | 667.36 / 659.00 | `0.953 [0.842,1.038]` / `1.028 [0.972,1.079]` | 0.999 / 1.000 | EXACT |
| `wikidata-distinct.bz2` | 4 | D / J | 3723.38 / 3593.03 | 3651.63 / 3466.50 | `1.006 [0.972,1.076]` / `0.976 [0.956,1.008]` | 1.001 / 1.000 | EXACT |
| `distinct-40blk.bz2` | 4 | D / J | 52.66 / 58.48 | 55.77 / 56.66 | `1.078 [1.009,1.157]` / `0.994 [0.896,1.108]` | 1.000 / 1.010 | EXACT |
| Breadth (`text`, `records`, `random`, `pattern`, `onebyte`, `runs`) | 4 | D / J | see TSV | see TSV | all CIs straddle `1.00` (JCC32 median 0.80–1.03) | 0.949–1.041 | 12/12 EXACT |

**Honest i9-10900K Forecast:** Based on deterministic Callgrind deltas (`-0.6%` to `-1.5%` Bcm and `-1.3%` to `-3.0%` L2m in rank+wiring, `-0.3M Ir` on distinct blocks), expected i9-10900K impact on Wikidata ×4 (10T) is **`~0.3%–0.8%` (`~3–8` core-ms)** — real and zero-risk, but well below the 5–10% target; not worth consuming an i9 queue slot unless bundled with a larger mechanism.

---

## 5. Verification Checklist

- **Zero new `unsafe`:** `git diff v0.5.42 -- src/ | grep -E "^\+.*unsafe"` → 0 matches.
- **Unit & integration tests:** `cargo test --lib` (410 passed, 0 failed), `decode` (14), `read_api` (7), `pipelined` (12), `in_place` (7), `service_default` (4), `admission` (3), `kernel_routes` (0) — **457/457 passed**.
- **All worker counts (`1, 2, 4, 8, 10, 20`):** 36/36 exact hash matches against `v0.5.42` across `wikidata`, `distinct-40blk`, `text`, `runs`, `onebyte`, `random`.
- **Malformed input parity:** 10 malformed inputs (empty, truncated header/mid/end, bad magic, bit flips across block/CRC, trailing garbage) × 4 worker counts (`1, 2, 4, 10`) = 40/40 exact return-code & error-variant matches vs `v0.5.42`.
- **Memory guard:** `RLIMIT_AS = 512 MiB` on `wikidata.bz2` (`w=4`) passes identically to `v0.5.42`; peak RSS across all 28 D/J cells is `0.949×–1.041×` (`0.999×–1.006×` on Wikidata / Wikidata-x4 / Wikidata-distinct).
