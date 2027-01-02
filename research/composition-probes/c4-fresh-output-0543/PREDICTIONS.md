# PREDICTIONS — `c4-fresh-output-0543`

Frozen **2027-01-02T14:40Z** before modifying any production code (`src/`).
Baseline: exact `v0.5.43` (`1da4e795`, `src/` identical to `v0.5.43`).
Target contract: **fresh whole output** (`decode_parallel` -> `placed::contiguous::budget::attempt_budget`).
Separately labelled control: **reusable output** (`try_decode_into` on pre-faulted buffer).
Constraints: **zero new `unsafe`**, no rewrite of rank/chase kernels, no increase in retained scratch, no repeat of pre-touch/prefault.

## 1. Exact 0.5.43 physical profile (`MODE: whole`, `wikidata x4`, 10T)

From `research/cost-map/calibrations/v0.5.43/calibration.json` (wall `103.89 ms`, CPU `1001.97 ms`, parallelism `9.64x`, `5.077 GHz`):

| Stage | Total core-ms | User core-ms | Kernel core-ms | Share |
|---|---:|---:|---:|---:|
| `spelling` | 335.95 | 165.67 | 170.29 | 33.53% |
| `chase_or_walk` | 180.10 | 138.98 | 41.11 | 17.97% |
| `joined_front` | 136.11 | 136.05 | 0.06 | 13.58% |
| `induction` | 118.89 | 118.21 | 0.68 | 11.87% |
| `wiring` | 97.82 | 97.78 | 0.05 | 9.76% |
| `crc` | 38.76 | 38.76 | 0.00 | 3.87% |
| `rank_front` | 36.99 | 34.56 | 2.43 | 3.69% |
| `magic_scan` | 13.89 | 13.86 | 0.03 | 1.39% |
| `pass1` | 13.59 | 6.07 | 7.52 | 1.36% |
| `huffman_scan` | 10.73 | 10.72 | 0.01 | 1.07% |
| `rle1` (`Program::edit`) | 10.40 | 9.25 | 1.16 | 1.04% |
| `other_overhead` | 4.84 | 2.81 | 2.03 | 0.48% |
| `mtf_rle2` | 2.37 | 2.22 | 0.14 | 0.24% |
| `libc` | 1.37 | 0.17 | 1.20 | 0.14% |
| `fallback_bwt` | 0.16 | 0.16 | 0.00 | 0.02% |
| **TOTAL** | **1001.97** | **775.27** | **226.70** | **100%** |

### Seven-category cost decomposition (`wikidata x4`, 10T, `838.8 MB` output = `204,786` 4 KiB pages)

1. **Required final stores (`838.8 MB`):** one sequential write pass over `dst` (`spelling` user work, ~165.7 core-ms including dictionary lookups + copies).
2. **Kernel zeroing (`226.70 core-ms`):**
   - `dst` pages (`204,786` 4 KiB pages, **unavoidable** on fresh anonymous 4 KiB memory): ~200–211 core-ms (`170.29` in `spelling` + `41.11` in `chase_or_walk`). Pre-touching merely moves this cost (`output-extent-admission` STOP, `owned-huge-first-touch` STOP, `direct-prefault-128k-readback`).
   - `Slab` fresh frames (**eliminable** by M2!): census measures `5,023` frames = `10.29 MB` (`2,512` pages) on `x4 10W`, `8,961` frames = `18.35 MB` on `c00 10W`, `6,505` frames = `13.32 MB` on `c04 10W`. At ~1.0 core-ms/MB on i9, ~10–18 core-ms.
   - Eager scratch zero-fills (**eliminable** by M3!): `edges` (`9.00 MB`, 39 calls), `syms` overlay (`4.05 MB`, 10 calls), `dense` resize (`2.10 MB`, 4 calls) = **`15.15 MB`** on `x4 10W` (~11–15 core-ms across `pass1`/`rank_front`/`other_overhead`/`libc`).
3. **Zero initialization (user-space `memset`):** `syms.resize(words, 0)` (`4.05 MB`), `edges.resize(need, 0)` (`9.00 MB`), `dense.out.resize(need, 0)` (`2.10 MB`), `construct_capped` `out.resize` (`1.39 MB` on `all256`).
4. **Duplicate writes:** on `Direct` blocks, `BackDirect` writes `m*2` bytes backward into `dst[safe_top..end]` (`218.35 MB` on `x4 4W`, `48.65 MB` on `x4 10W`, `140.61 MB` on `c04 4W`), then `spell_direct_crc` overwrites those exact pages.
5. **Relocation:**
   - `evacuate_to_edges_u16_with` copies **27.5%** of `backD` on Wikidata (`60.01 MB` on `x4 4W`, `13.15 MB` on `x4 10W`) and **45–48%** on distinct chunks (`64.05 MB` on `c04 4W`, `49.36 MB` on `c00 4W`).
   - `reserve_past`: `0` copies on ordinary corpora (`epochs = 1`); `1` fresh allocation on high-expansion (`runs`/`onebyte`/`all256`/`pattern-gen`, `99,981 B` copied on `pattern-gen`).
   - `shrink_to_fit` (`mremap`): negligible (<0.1 ms).
6. **Edit / CRC traversals:** `rle1` (`Program::edit` / `interval_rle`) = `10.40 core-ms` (1.04%); `crc::update_with` = `38.76 core-ms` (3.87%, already L1d-tiled at 16 KiB). Prior STOPs (`chunk-congruent-placement`, `crc-sparse-frobenius-fold`, `settled-word-quanta`) establish these are already near-floor; not reopened here.
7. **Allocator faults (VM baseline `baseline-0543.tsv`):**
   - `wikidata 10W reuse`: `8,335` minor faults, `39.92 ms` sys CPU (zero `dst` faults — pure scratch/Slab!).
   - `wikidata-x4 10W reuse`: `10,100` minor faults, `75.56 ms` sys CPU.
   - `c00 10W reuse`: `7,906` minor faults, `31.85 ms` sys CPU.
   - `c04 10W reuse`: `9,691` minor faults, `34.81 ms` sys CPU.

## 2. Key census finding (`census-0543.tsv`)

| Corpus | W | Direct % | `fitsQ / total` | `backD` MB | `evac` MB | `evac/backD` | `Slab` touched MB | `edges+syms+dres` MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata` | 4 | 82.8% | 232 / 232 | 53.85 | 14.85 | 27.6% | 2.91 | 5.76 |
| `wikidata` | 10 | 15.5% | 232 / 232 | 9.70 | 2.51 | 25.8% | 8.62 | 11.57 |
| `wikidata-x4` | 4 | 84.1% | 928 / 928 | 218.35 | 60.01 | 27.5% | 3.31 | 7.80 |
| `wikidata-x4` | 10 | 18.9% | 928 / 928 | 48.65 | 13.15 | 27.0% | 10.29 | 15.15 |
| `c00` | 4 | 65.9% | 340 / 340 | 104.35 | 49.36 | 47.3% | 5.94 | 6.73 |
| `c00` | 10 | 14.1% | 340 / 340 | 22.70 | 10.98 | 48.4% | 18.35 | 14.37 |
| `c04` | 4 | 83.1% | 373 / 373 | 140.61 | 64.05 | 45.6% | 3.22 | 5.61 |
| `c04` | 10 | 25.2% | 373 / 373 | 42.14 | 18.96 | 45.0% | 13.32 | 12.50 |

**100.0% of blocks (`1,873/1,873`) fit inside the existing warm `queues_buf` (`ROOM = 1,424,304 B`) with zero extra allocation.**

## 3. Prospective mechanism pricing (i9 `x4 10T`, before any code edit)

- **M3 — Lazy zero-init for `syms` overlay (`try_zeroed`), `edges` (`vec![0u32; need]` when empty), `dense.out`:**
  - Mechanism: eliminates eager `memset` on unused upper tail of `syms` (4.05 MB), `edges` (up to ~6 MB of initial allocations), and `dense.out` when growing from empty.
  - Expected saving (`x4 10T`): `2–6 core-ms` (`0.2–0.6%` CPU, `0.2–0.6 ms` wall). Small, clean, safe win.
  - Expected counter signal: `ru_minflt` drops by ~`500–2,000` on 10W (both fresh and reuse); `sys_ms` drops on 10W.

- **M1 — Forward chase into warm `queues_buf` (eliminate `dst`-tail double-write & evacuation):**
  - Mechanism: `ForwardDirect` chases `u16` pages into the already-warm, already-dead `queues_buf[0 .. num_pages * 1024]` instead of `dst[safe_top..end]`. Eliminates ALL `safe_top` checks, ALL `evacuate_to_edges_u16_with` copies (`60–64 MB` on 4W, `~72–77 MB` with M2 on 10W), and ALL duplicate writes to cold `dst` tail pages (`~218–260 MB`).
  - Expected saving (`x4 10T` alone, 18.9% direct): `1–4 core-ms` (`0.1–0.4%` CPU); **with M2 (~95%+ direct)**: `10–25 core-ms` (`1.0–2.5%` CPU, `1.0–2.5 ms` wall), larger on `c00`/`c04` where `evac/backD` is 45–48%!
  - Expected counter signal: `evac_bytes -> 0`, `back_direct_bytes -> 0` (moved into warm `queues_buf`), fewer `spelling` + `chase` instructions and L2 write misses on `x4` and `c04`. Note: `dst` page faults themselves move from `chase` to `spelling` (zero net change in `dst` faults — only duplicate writes + evac + cold L2 interference are eliminated).

- **M2 — Early length publication (`Plan` before `chase_pages`) + post-chase `take_carved` direct claim:**
  - Mechanism: publish `Plan { end, level, len, crc }` right after `Program::edit` completes, advance `front` carving `dst` slices into `st.carved`, run `chase_pages` immediately into warm `queues_buf`, then `take_carved(i)`:
    - If `Some(dst)` (expected **90–99%** at 4W and 10W, up from 14–25% at 10W!): spell directly on the same core, zero `Slab` frames touched, zero `Program` swap, zero cross-core tape/dictionary transfer!
    - If `None` (rare): copy only the `num_pages` chased pages into `tape` frames (or `buf.pre`) and enqueue `Pending`.
  - Expected saving (`x4 10T`, combined M1+M2):
    - Eliminates `~10.3 MB` (`x4`), `~13.3 MB` (`c04`), `~18.4 MB` (`c00`) of `Slab` fresh-page kernel zeroing (`~2,500–4,500` minor faults!)
    - Eliminates `~681 MB` (`x4`), `~252 MB` (`c04`), `~265 MB` (`c00`) of cross-core `Buffer::program` handoff
    - Total combined **M1+M2+M3** forecast on i9 `x4 10T`: **`18–45 core-ms` (`1.8–4.5%` CPU, `1.5–4.0 ms` wall)**; on 4-vCPU VM: expect **2–6% faster fresh** on `wikidata`/`x4`/`c00`/`c04` at 4W and **4–10% faster fresh/reuse** at 10W due to huge `Slab` fault reduction!
  - Expected counter signal: `direct%` jumps from `14–25%` -> `>90%` at 10W; `slab_fresh_frames` drops by `>80%`; `ru_minflt` drops by `2,500–8,000` at 10W (both fresh and reuse!); `ru_maxrss` flat or lower.

## 4. Frozen decision rules

- **Correctness (hard gate):** exact byte-for-byte hash parity vs `mibz2::decode` on every corpus, worker count (`1, 2, 4, 10, 20`), both D and J layouts; `cargo test` (default + `--features pooled-division`) passes; **zero new `unsafe`**; no increase in retained scratch / RSS > +1%.
- **Publish / keep a mechanism** if in paired interleaved D and J rounds (≥12 rounds on primary corpora):
  - **Fresh whole output** (primary contract) improves beyond noise (`upper 95% CI < 1.000` in at least one of D/J and `point <= 1.000` in both) OR removes a verified material cost (`ru_minflt` / `sys_ms` / `evac_bytes` / `slab_fresh_frames`) with neutral wall (`95% CI` spans `1.000` and point `<= 1.005`), AND
  - No guard regression (`small-54k`, `tiny-1k`, `runs`, `onebyte`, `pattern-gen`, `all256`, `reuse` control) beyond `1.02` point (with `lower CI <= 1.00`).
- **STOP a mechanism** if its attainable whole-call saving is negligible (`<0.2%` CPU AND negligible fault/traffic reduction) or it regresses D or J beyond noise without an offsetting repair.
- **Schedule:** reassess at **15:22Z** (60 min from session start); finish cleanly by **15:52Z** (90 min).
