# Joint Ranking, Constructor-First Price Ceilings, and Frozen Whole-Call Forecasts

Calibrated to **PR #4114** (`master a60552ac`: `127.09 ms`, `1.414 GB` read + `1.840 GB` write = `3.254 GB`, `25.7 GB/s` bus rate) and **v0.5.38** release (`125.77 ms`, `3.269 GB`).

**PR #4114 calibration lesson enforced:** A2 (`#4109`) removed `-201M Ir` of `rep stosb` and `-25 MB` of writes, yet added **`+160 MB` DRAM reads** and regressed **`1.0044 [1.0019, 1.0069]`** (`+0.59 ms` over 240 pairs, user `+9.6 ms`). Every candidate below is scored on **`DLmr` (reads) separately from `DLmw` (writes)**, **`Bcm` (branch mispredicts)**, and **active working set vs allocation capacity**.

---

## 1. Joint Ranking of All 6 Candidates (Independent Invention + Adversarial Check)

| Rank | ID | Mechanism | Verdict | Why (Constructor-First Price Ceiling vs Measured Cost) |
|---:|---|---|---|---|
| **1** | **`M1a v2`** | **Branchless packed `Program` dictionary** (`offs: Vec<u32>` + `bytes: Vec<u8>` with `0..256` literals inline + `16 B` zero guard, inline 16 B store in `seal`, `spell_packed_avx2` matching `spell_inline_long_avx2`) | **SURVIVOR (prototype ready)** | Beats `base` inside `spell` on **every metric** (`-327k Ir`, `-543k D1mr`, **`-3.91k DLmr`**, `-14.0k DLmw`, **`-155.8k Bcm`**). Cuts **active `Program` dict** `-24.5%` (`wikidata`) / `-36.5%` (`c06`). At `2 MiB` L3: **`c06` `DLmr -126.3k (-8.08 MB)` + `DLmw -171.8k (-11.00 MB)`**, `wikidata` `DLmw -90.1k (-5.77 MB)` / `DLmr +0.7k` / `Bcm -118.3k`. Small `+19.1M` (`wikidata`) / `+26.9M` (`c06`) `Ir` overhead sits outside `spell` (`seal` `offsets.push` + `interval_rle` branch). |
| **2** | **`M3`** | **`no-strip-copy`** (pass `&r.strips` directly into `rank_nodes_from_edges`, drop `39 KiB` `copy_from_slice` into `o.edges[..3*ns]`) | **OVERLAPS `b2v9` (#4106)** | Removes `9.02M Ir` / `146k D1mr` / `43.2k DLmw` in `__memcpy_avx_unaligned_erms`, does **not** shrink `o.edges` (`m*4 > 17*ns+12` on 601/601 blocks). **`b2v9-vs-base.patch` already includes this exact change** — do NOT double-count. |
| **3** | **`M2 v2`** | **`tape-esc-side`** (1 B `low` + 2 B `ext` side stream, `esc = argmin(r.thin.0)`, zero occurrences on 601/601 Open blocks, branchless AVX2 pack in `chase_pages_esc`, inline literal-run copy in `spell_esc_page_avx2`) | **STOP (Comet Lake AVX2)** | Cuts `Program` tape **`-31.6%`** (`wikidata`, `-67.1 MB` x4) / **`-27.3%`** (`c06`) and **`2M` `DL` by `-94.8k` (`wikidata`) / `-953.3k` (`-61.0 MB`, `c06`)**. Repairing v1's bugs dropped `Ir` from `+300M → +11.8M` and `Bcm` from `+10.97M → +5.13M` (`wikidata`), **still `+5.13M Bcm` (`wikidata`) / `+16.48M Bcm` (`c06`, `+68.6%`)**. At 16 cyc/Bcm, `+7.3 ms` (`wikidata` x4) / `+5.9 ms` (`c06`) crushes the `-0.23 to -2.4 ms` memory ceiling (~5–7× worse). **Reopen condition:** CPU with AVX-512 VBMI2 `vpcompressw` / `vpexpandb` or a branchless tape codec. |
| **4** | **`M4`** | **`rle-edit-delta`** (store delta edits instead of cloning RLE1-expanded `LONG` words in `interval_rle.rs:688-691`) | **STOP (price ceiling)** | Saves `6.36 KiB/blk` (`-6.07 MB` x4) on `wikidata`, but only **`0.34 KiB/blk` (`-0.33 MB` x4 equiv)** on `c06` (`0 B` median). Price ceiling is `[-0.023, -0.236 ms]` on `wikidata` and `[-0.001, -0.013 ms]` on `c06` — cannot pay for added edit-list branching in `LONG` emit. |
| **5** | **`M5`** | **`flat-slice-reclaim`** (compact `FlatSlice` mid-elimination to cut `138 KiB` stop toward `47 KiB` live) | **STOP (price ceiling)** | Only `1/233` (`wikidata`) and `0/368` (`c06`) exceed 256 KiB. Triggering at 128 KiB fires on `173/233` `wikidata` blocks, adding `~45 MB` read + `~45 MB` write (`~90 MB` L1/L2 traffic on x4) to reclaim `~10–40 KiB` of already-allocated `s.rle` tail. Confirmed by `side1-covering-guarded-pool`: reclaiming dead `FlatElim` only pays when bundled with `G32`. |
| **6** | **`M6`** | **`strips-cap-trim`** (shrink `r.strips` reserve from `620 KiB/w` to `~64 KiB`) | **STOP (capacity only)** | `Vec::reserve` does not fault untouched pages: saves **0 active bytes, 0 DRAM reads, 0 DRAM writes**. Explicitly excluded as non-active-set. |

---

## 2. Deterministic 3-Scale Cachegrind Matrix (`--cache-sim=yes --branch-sim=yes`, `threads=1`)

*Note:* `proto_bench` includes `fnv1a` outside decode (`419.4M Ir`, `3.276M DLmr` on `wikidata`), identical across every arm; deltas cancel it completely. Consolidated machine-readable outputs: `results/cg_all_summary.json` (raw `.cg` logs omitted to keep the repository compact).

### `wikidata.bz2` (431 blocks, 233 Open) — Deltas vs `base`

`base` (`2M`): `Ir=3,043,954,226`, `D1mr=39,966,044`, `D1mw=12,898,646`, `DLmr=3,705,428`, `DLmw=7,243,886`, `Bcm=11,480,275`.

| Arm | `dIr (2M)` | `dD1mr (2M)` | `dD1mw (2M)` | `dDLmr (2M)` | `dDLmw (2M)` | `dBcm (2M)` | `dDL_tot (256K)` | `dDL_tot (16M)` |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| **`m1a_v2`** (`dict-packed-lit`) | +19,101,467 | **-555,254** | +15,670 | +706 | **-90,132** | **-118,275** | **-108,599** | +21,326 |
| `m1a` (v1, runtime memcpy) | +25,656,517 | -552,426 | +15,895 | +575 | -90,033 | -10,577 | -109,683 | +21,321 |
| `m3` (`no-strip-copy`) | +9,948,997 | -209,218 | -127,754 | +132 | +43,149 | -179,720 | -172,164 | +0 |
| `m2_v2` (`tape-esc-side`) | +11,823,477 | +375,692 | +469,209 | -8,990 | -85,821 | **+5,131,130** | -406,202 | +1,078 |
| `m2` (v1, scalar+memcpy) | +300,114,723 | +339,426 | +556,411 | -8,650 | -87,833 | **+10,972,178** | -411,721 | +1,086 |
| `m123` (v1 combined) | +320,589,560 | -269,356 | +407,722 | -3,678 | -130,686 | **+10,954,384** | -707,198 | +22,637 |

### `c06.bz2` (400 blocks, 368 distinct Open) — Deltas vs `base`

`base` (`2M`): `Ir=6,859,769,592`, `D1mr=100,454,154`, `D1mw=25,283,692`, `DLmr=6,685,802`, `DLmw=17,765,783`, `Bcm=24,018,632`.

| Arm | `dIr (2M)` | `dD1mr (2M)` | `dD1mw (2M)` | `dDLmr (2M)` | `dDLmw (2M)` | `dBcm (2M)` |
|---|--:|--:|--:|--:|--:|--:|
| **`m1a_v2`** (`dict-packed-lit`) | +26,870,358 | **-1,375,224** | **-98,185** | **-126,254** | **-171,793** | **-77,622** |
| `m1a` (v1, runtime memcpy) | +47,861,868 | -1,393,453 | -119,319 | -126,299 | -172,751 | +330,503 |
| `m2_v2` (`tape-esc-side`) | +207,515,813 | +1,334,478 | +1,498,216 | -145,430 | -807,886 | **+16,479,655** |

*Crucial `M1a v2` scale contrast on `c06`:* At `16M` L3 (`m1a` v1 measured), `DLmr` is `+205` and `DLmw` is `-3,300` — proving **`-298.0k` (`-19.07 MB`) at `2M` L3 is genuine `2 MiB` L3-cliff relief**, not noise!

---

## 3. Overlap Matrix with `b2v9` (#4106) and 2 KiB Shared Frame Pool (`54b17ed5`)

| Survivor / Arm | Overlap with `b2v9` (`research/cheap-strip-constructor`, #4106) | Overlap with 2 KiB Shared Frame Pool (`claude/loving-goodall-dg1hv3`, `54b17ed5`) |
|---|---|---|
| **`M1a v2`** (`dict-packed-lit`) | **0% semantic overlap** (disjoint from strip constructor; minor rebase in `interval_rle.rs` `word_slice`/step-6 edit if `b2v9` merges first). | **0% overlap** (frame pool covers `OutQ16` rank chunks + `Program` page tape only, never `Program` dictionary!). |
| **`M3`** (`no-strip-copy`) | **100% overlap** (`b2v9-vs-base.patch` already deletes `self.edges[..3*ns].copy_from_slice(&r.strips)` and passes `&r.strips`!). | **0% overlap**. |
| **`M2 v2`** (STOP) | **0% semantic overlap**. | Would compose multiplicatively (`-31.6%` fewer 2 KiB tape frames), **blocked by `+5.13M / +16.48M Bcm` on Comet Lake AVX2**. |

---

## 4. Frozen Whole-Call i9-10900K Forecasts (10T, Fresh Output — NOT Measured on i9)

Baseline: `v0.5.38` `125.77 ms` (`3.269 GB`); PR #4114 `master` `127.09 ms` (`3.254 GB`).

| Candidate | Corpus | `api_ms` ratio [90% band] | Wall Δ (ms) [90% band] | `ΔDRAM` (MB, 1×) | Key risk / uncertainty |
|---|---|---|---|--:|---|
| **`M1a v2`** (`dict-packed-lit`) | `wikidata-x4` (932 Open) | **`0.996 [0.988, 1.006]`** | **`-0.5 [-1.5, +0.8]`** | **-23.1 MB** (`DLmw -360.5k`, `DLmr +2.8k`) | `wikidata` `2M` `DLmr` is flat (`+0.7k`); gain relies on `-555k×4` `D1mr`, `-118k×4` `Bcm`, and `-23.1 MB` `DLmw` (recall PR #4114: write-only savings can be attenuated at the IMC). Re-test removing the remaining `+19.1M` `Ir` in `seal`/`interval_rle` (`const PACKED` monomorphization) before an i9 slot. |
| **`M1a v2`** (`dict-packed-lit`) | `wikidata-distinct` (`c06` scaled to 3,532 blks, `631.2 ms`) | **`0.989 [0.978, 0.999]`** | **`-6.9 [-13.9, -0.6]`** | **-168 MB** (`DLmr -1.11M`, `DLmw -1.52M` scaled) | Stronger on distinct blocks because larger `m` and `D` push the 10-worker set to `23.6–34.9 MiB` (> 20 MiB L3!). Both `DLmr` **and** `DLmw` drop cleanly. |
| **`M1a v2` + `b2v9`** | `wikidata-x4` | Additive with `b2v9` (minus `0` overlap — **`M3` already inside `b2v9`**) | `b2v9` Δ + `[-1.5, +0.8]` | `b2v9` - 23.1 MB | Minor rebase in `interval_rle.rs`. |
| **`M1a v2` + Frame Pool** | `wikidata-x4` | Additive (**0% overlap**) | Pool Δ + `[-1.5, +0.8]` | Pool - 23.1 MB | Completely disjoint buffers. |

**Recommendation:** Keep **`M1a v2`** as a **strong secondary survivor** (especially compelling on **distinct/larger-`D` corpora** where both `DLmr` and `DLmw` drop!). Before spending an i9 slot on `M1a v2` alone, specialize `interval_rle::edited_length` on `const PACKED: bool` to remove the last `+19M` (`wikidata`) / `+27M` (`c06`) `Ir` overhead, and consider pairing it with the 2 KiB shared frame pool (0% overlap) or `b2v9` (#4106).

---

## 5. Verification & B5 Safety Audit (`M1a v2`)

- **Exactness (`verify_all.py`):** Byte-for-byte identical to `decode_parallel` on `wikidata.bz2` (`209,700,196 B`, FNV `7e03818a3b10adaa`), `c06.bz2` (`331,200,000 B`, FNV `93916e754eda7091`), `syn_all256.bz2`, `syn_rle1.bz2`, `syn_mix.bz2`.
- **Multi-epoch growth:** Identical output at `reserve = 512 KiB`, `1 MiB`, `10 MiB` on `wikidata.bz2` (`VmHWM` within ±1 MiB on 930 MiB `wikidata-x4`: `~0.1%`, as expected for ~0.6 MiB live reduction).
- **Malformed/CRC parity:** **9/9** identical refusals (`empty`, `not_bz2`, `bad_hdr`, `trunc_10`, `trunc_half`, `trunc_1`, `trailing`, `flip_mid`, `flip_crc`).
- **Unit tests (`open::out_tail_tour::`, release):** **`5/5` passed** (`0` failed; `353` filtered out), including `direct_page_and_exact_tail`, `disjoint_page_order_and_overflow_tile` (which caught and fixed an early `None` return when `!avx2` in `spell_program_page_packed` so `Kernels::scalar()` cleanly falls through to the exact scalar loop), `miri_reject_a_disconnected_primary_cycle`, `size_the_tape_independently_of_the_construction_area`, and `miri_const_bits_chase_matches_v2_fast`.
- **Peak RSS (`wikidata-x4`, 10T, VM):** `base` median `930.5 MB` (`930.2–931.7`), `m1a_v2` median `931.5 MB` (`930.8–932.7`) — neutral within noise.
- **B5 Safety (`m1a-v2-dict-packed-lit.patch`):**
  - `program.rs` remains **`#![forbid(unsafe_code)]`**.
  - Two small `unsafe` blocks:
    1. `out_scratch_flat.rs` (`seal` short-word append): checks `if sl + INLINE > spelling.capacity() { spelling.reserve(sl.max(4096)); }` before `copy_nonoverlapping(arr.as_ptr(), spelling.as_mut_ptr().add(sl), INLINE)` and `set_len(sl + wlen + 1)`. Because `wlen < INLINE` and `reserve(sl.max(4096))` guarantees `capacity - sl >= 4096 >= INLINE`, both the 16-byte write and `set_len` stay strictly in bounds. Note for production port: `(sl + wlen + 1) as u32` relies on the bz2 block/arena bound (`<< u32::MAX`); a production port should add a `u32::try_from` check or document the invariant explicitly.
    2. `out_tail_tour.rs` (`spell_packed_avx2`): checks `page.len() % 2 == 0`, `offs.len() >= 2`, `bytes.len() >= INLINE`, and guards the AVX2 path with `avx2` (falling back to the safe scalar loop otherwise). Every `u16` code `w` satisfies `w + 1 < offs.len()`, and `INLINE` zero guard bytes are appended to `bytes` in `Program::capture` so `bytes[s..s+INLINE]` is always in bounds for `len <= INLINE`.
- **Clean patch check:** `git apply --check` passes cleanly on `origin/master` `d870a2a5` for `m1a-v2-dict-packed-lit.patch` (as well as archived `m3-no-strip-copy.patch` and `m2-v2-tape-esc-side.patch`).
