# Results: Inverse-Order (`LF`) Open Wiring & Right-Aligned Backward 4-Lane Slab Emission

- **Investigation:** `decoder-composition--inverse-lf-open-wiring`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:** `inverse-lf-open-wiring`, `right-aligned-bwd-open-lanes`
- **Session:** `e03d09eaa835` (`antigravity`)
- **Base `origin/master`:** `f9113c954811e66c2ed2142f51a298cb6a5c780b`
- **Frozen pre-data protocol:** commit `badf24f3` ([`PROTOCOL.md`](PROTOCOL.md), SHA-256 `2a83ed5ccec4ff5ab1295cba831ea5bb6fb1b5eab2c3cbe980de7997a26f869d`)
- **Frozen Stage 2 implementation:** commit `529cf3e9` (`#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` 4/4 PASS; zero edits to `src/`, root `Cargo.toml`, `frontier/atlas/catalog.json`, or `bench/workstation-queue.txt`)
- **Frozen binaries (`data/binaries.sha256`):**
  - `default`: `0261d3a2189a37643bb50960a3863852e679d8e37faa08d59187a06bbf014408`
  - `jcc32` (`-x86-align-branch-boundary=32` + `fused+jcc+jmp`): `a341eaa5d91b6a704d3969430af2432c9e3d9d4885295e574f92f72c20fe48ce`
- **Corpus:** Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; `431` blocks, `233` Open-admitted: `117` train `[0..117]` / `116` held-out `[117..233]` `104,398,845` B) + deterministic `guard_text`, `guard_runs`, `guard_random`, `guard_records` (`23` blocks).
- **Hardware & timing:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2/BMI2), `rustc 1.100.0 (0ef1bc386 2026-11-09)`, pinned CPU 0 (`taskset -c 0`), `n = 11` interleaved rotating repeats (`n = 7` on guards), nanosecond thread CPU time (`/proc/thread-self/schedstat` field 0) + wall time (`VALID` iff control spreads `<= 1.25`), plus deterministic Valgrind Callgrind (`--cache-sim=yes`, `32 KiB L1d / 256 KiB L2`). Local VM diagnostic measurements only; not physical i9-10900K adoption evidence.
- **Effort consumed:** ~1.4 active hours (within the 1.5 h budget).

## 1. Strict C2 Dispositions

- **Rule 0 (Exactness, Malformed-Input Parity & Safety): PASS (100% on frozen binaries, zero failures).**
  - `#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings` clean.
  - Exhaustive & seeded unit tests (`cargo test --release`): `71,720` binary checks ($n=1..8$, every `p`, `limit ∈ {1,2,3,4,8}`, 4 modes), `363` ternary columns ($n=1..5$, every `p`, `limit ∈ {1,2,4}`), `300` seeded random multi-cycle/periodic/SLAB-crossing columns ($n = 64..16384$), and fused-MTF error/non-injective parity (`RunTooLong`, `BlockTooLong`, `BadOrigPtr`, non-injective `seq_to_unseq`).
  - Full real-corpus verification (`data/stage0_verify.txt`): **`6,465 / 6,465`** block-arm checks across all `431` Wikidata blocks (`233` Open + `198` runts/non-Open) + **`345 / 345`** guard block-arm checks + `3/3` corrupt-stream parity checks (`NotBz2`, truncated, bit-flip CRC).
- **Rule 1 (Paid Open `C + E` Gate on held-out `wikidata[117..233]`, `<= 0.92x` & `-40%` `Pass1+Wire` `Ir` / `-15%` total `Ir`): DECISIVE FAIL — SCOPED OBSTRUCTION.**
  - On every `VALID` held-out cell (`default COLD64M` and `jcc32 COLD64M`) and corroborated by all retained `VOID` `WARM` cells, **every** inverse-order `LF` wiring arm is **`DISJOINT_SLOWER`** than both `C1_matched_fwd` and `C0_prod_open`:
    - Best arm (`v2_inv_lim24_u8`, `LIMIT=24`, packed `u64` `ActiveBand`, unconditional 8-wide sequential store): **`1.1115x [1.0947, 1.1517]`** (`default COLD64M VALID`), **`1.1365x [1.1090, 1.1802]`** (`jcc32 COLD64M VALID`).
    - Matched `LIMIT=16` (`v1d_inv_thinbuf_u8`): **`1.1392x [1.1132, 1.1672]`** (`default COLD64M VALID`), **`1.1518x [1.1355, 1.1713]`** (`jcc32 COLD64M VALID`), with **`+709.9 KiB`** peak scratch for `thin_runs: Vec<u16>`.
    - Zero-extra-scratch (`v1a_inv_reread`, `-19.5 KiB` peak scratch vs `C1`): **`1.2767x [1.2534, 1.2994]`** (`default COLD64M VALID`), **`1.2579x [1.2374, 1.2802]`** (`jcc32 COLD64M VALID`).
  - Deterministic Callgrind on held-out (`data/stage2_callgrind_heldout_l2_256k.txt`): `Pass1 + Wire` `Ir` **rose `+47.0%`** (`506.2 M -> 744.2 M Ir`) and total Open `Ir` **rose `+18.4%`** (`1,347.1 M -> 1,595.0 M Ir` at `L=16`; `1,571.3 M = 1.166x` at `L=24`).
- **Rule 2 (Full Worker `MTF + C + E + RLE1 + CRC` Gate & Guards): DECISIVE FAIL — SCOPED OBSTRUCTION.**
  - `jcc32 WARM VALID` (`f0_spread = 1.0734`): best inverse-LF arm with AVX2 MTF (`f3_inv_avx2_mtf_l24`) runs **`1.1241x [1.1092, 1.1466]`** of `f0_shipped_avx2_open` (`1.1373x` vs `f1_matched_fwd_avx2`). Safe-Rust fused MTF (`f5..f7`) runs `1.5435x–1.5584x` (confirming safe scalar MTF cannot match `runs::front_avx2`, matching `f8_shipped_scalar_mtf_open = 1.4828x`).
  - Guards (`default`, `n = 7`): `guard_records.bz2` (10/10 Open blocks, `spread = 1.089` VALID) regresses **`1.1706x [1.1353, 1.1873]`** (`L=16`) and **`1.1473x [1.1052, 1.1693]`** (`L=24`); non-Open guards (`guard_text`, `guard_random`) stay neutral (`0.966x–1.000x`).

## 2. Primary Scientific Finding: The `OutQ16` Band-Amortisation Law

Deterministic Valgrind Callgrind (`32 KiB L1d / 256 KiB L2`) on held-out `wikidata[117..233]` (`116` blocks, `104.40 MB`) isolates the exact causal mechanism:

| Phase | `c1_fwd` (`OutQ16`, `L=16`) `Ir` | `v1d_u8` (Inv-LF, `L=16`) `Ir` | `v2_lim24` (Inv-LF, `L=24`) `Ir` | `c1_fwd` L2 `DLmr / DLmw` | `v1d_u8` L2 `DLmr / DLmw` |
|---|---:|---:|---:|---|---|
| **`Pass1`** | `460.8 M` (`171.4 M` `OutQ16::push`) | `433.3 M` (`-6.0%`) | `432.6 M` (`-6.1%`) | `259K / 378K` | `256K / 341K` |
| **`Induced`** | `363.1 M` | `362.6 M` (`-0.1%`) | **`276.0 M` (`-24.0%`)** | `150K / 704K` | `140K / 701K` |
| **`Wire`** | **`45.3 M`** (`OutQ16` 8× SIMD) | **`310.9 M` (`6.86x`)** | **`313.1 M` (`6.90x`)** | `488K / 772K` | **`281K / 733K` (`-20%`)** |
| **`Pass1 + Wire`** | **`506.2 M`** | **`744.2 M` (`1.470x`)** | **`745.7 M` (`1.473x`)** | `746K / 1,150K` | **`537K / 1,075K` (`-15%`)** |
| **`Walk (4-lane)`** | `477.9 M` (`run::<4>`: `366.7 M`) | `488.2 M` (`run::<4>`: `374.2 M`, `+2.1%`) | `549.6 M` (`+15.0%`) | `9.52M / 1.78M` | `9.62M / 1.82M` (`+1.1%`) |
| **Total Open (`C + E`)** | **`1,347.1 M` (`12.90 Ir/B`)** | **`1,595.0 M` (`15.28 Ir/B`, `1.184x`)** | **`1,571.3 M` (`15.05 Ir/B`, `1.166x`)** | `10.42M / 3.64M` | `10.30M / 3.59M` (`-1.2%`) |

**Three locked mechanistic laws:**

1. **`OutQ16` is cheap (`216.7 M Ir = 2.08 Ir/B`) and its band-amortisation beats any `L`-order per-run wiring:** Inside `c1_fwd`'s `460.8 M Ir` `Pass1`, `OutQ16::push` accounts for only **`171.4 M Ir` (`37.2%`)**; the remaining `289.4 M Ir` (`62.8%`) is irreducible `records` scanning, `maximal()` merging, and `thin`/`thick` counting. By transposing `~7.5M` short thin runs (mean width `1.7` rows) into `256` dense byte-grouped `u16` streams, `OutQ16` enables `wire_fwd_edges` to amortise every band lookup across **`~1,500` consecutive retained rows (`3.3 Ir/row`, `45.3 M Ir` total)** in an 8-wide SIMD loop. Eliminating `OutQ16` via sequential `L`-order wiring (`edges_bwd[j] = Phi(pi_ret(j))`) does cut `Pass1 + Wire` 256 KiB L2 misses by **`-15%` to `-27%`** (`1,612K` vs `1,896K` on `v1d_u8`; `1,337K` vs `1,834K` on `v1a_reread` train) and trims `v1a` peak kernel scratch by `-19.5 KiB`, **yet adds `+265.6 M Ir` in `Wire_bwd` (`310.9 M` vs `45.3 M`, `6.86x`)** because per-run decode + 256-entry `active[a]` RMW + band-boundary check + sequential store executes `~7.5M` times instead of `~8K` band steps.
2. **Stage 1b optimization progression (confirming we hit the algorithmic floor, not a codegen artifact):**
   - Fixing `WalkBwd`'s dynamic slice-range check (`o - INLINE..o` → `s..s + INLINE`) cut `WalkBwd` to within `+2.1% Ir` and `+1.1%` 256 KiB L2 read misses of shipped `WalkFwd`, proving **exact direction symmetry**: backward (`LF`) 4-lane right-aligned bounded-slab emission has zero L2 locality penalty relative to forward (`FL`) emission.
   - Packing `ActiveBand` into `[u64; 256]`, returning `j` by value (eliminating stack spills), and using unconditional 8-wide sequential stores (`ThinBufUncond8`) improved inverse-LF wiring from `1.264x` (`v1a`) → `1.195x` (`v1b`) → `1.153x` (`v1c`) → `1.139x` (`v1d_u8`) → `1.112x` (`v2_lim24_u8`), hitting the per-run `Wire_bwd` instruction floor (`~41 Ir/thin-run` including `uint_macros`, `cross_band`, and `tail_gt`).
3. **Cross-stage implication for 10 GB/s:** Because `289.4 M Ir` of `Pass1` is record-scanning/merging and `OutQ16` already achieves `2.08 Ir/B` (`171.4 M + 45.3 M`) for the full `L <-> F` transposition + wiring, do **not** attempt to speed up `OpenCells` by replacing `OutQ16` with any second-pass `L`-order run-by-run wiring. To cut `Pass1 + Wire` toward `<= 10.3 Ir/B` total decoder work, either: (a) fuse SIMD `runs::front_avx2` directly with `OutQ16` to eliminate `records` materialisation and `maximal()` (`289 M Ir`), or (b) eliminate the `edges[m]` table entirely via an upstream run/band-space representation.

## 3. Stage 2 Held-Out Confirmation Tables (`wikidata[117..233]`, `116` blocks, `n = 11`)

### Open `C + E` (Thread CPU Median ms & 95% Paired Bootstrap CI)

| Cell (`c0`/`c1` spread) | `c0_prod` | `c1_fwd` | `v1a_reread` (`vs c1`) | `v1b_thinbuf` (`vs c1`) | `v1c_v4` (`vs c1`) | `v1d_u8` (`vs c1`) | `v2_lim24_u8` (`vs c1`) | `v2_lim32_u8` (`vs c1`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `def COLD64M` (`1.092`/`1.082` **VALID**) | `264.7` | `262.2` | `333.3` (`1.277x`) | `313.4` (`1.195x`) | `300.8` (`1.153x`) | `299.5` (`1.139x`) | **`293.0` (`1.112x`)** | `297.5` (`1.142x`) |
| `jcc32 COLD64M` (`1.058`/`1.058` **VALID**) | `237.1` | `239.5` | `306.4` (`1.258x`) | `293.1` (`1.222x`) | `281.9` (`1.157x`) | `275.2` (`1.152x`) | **`275.1` (`1.137x`)** | `277.3` (`1.164x`) |
| `def WARM` (`1.061`/`1.582` VOID*) | `263.7` | `263.5` | `337.1` (`1.268x`) | `313.2` (`1.188x`) | `312.4` (`1.181x`) | `301.7` (`1.139x`) | `296.4` (`1.131x`) | `300.2` (`1.142x`) |
| `jcc32 WARM` (`1.051`/`1.407` VOID*) | `231.9` | `236.7` | `300.1` (`1.260x`) | `292.0` (`1.230x`) | `274.5` (`1.159x`) | `272.2` (`1.149x`) | `270.4` (`1.133x`) | `271.5` (`1.151x`) |

*\*`WARM` runs retained verbatim in `data/` (including `stage2_def_open_warm_run1_void.tsv`); single VM preemption spikes pushed `c1_spread > 1.25`, while `c0_spread` remained `1.051–1.061` and every median ratio agrees within `<= 2%` of the clean `VALID` `COLD64M` cells.*

### Full Worker `MTF + C + E + RLE1 + CRC` (`jcc32 WARM`, `f0_spread = 1.0734` **VALID**)

| Arm | CPU ms | `vs f0_shipped [95% CI]` | `vs f1_matched [95% CI]` |
|---|---:|---:|---:|
| `f0_shipped_avx2_open` | `301.0` | `1.0000` | `1.0109 [0.9956, 1.0220]` |
| `f1_matched_fwd_avx2` | `299.3` | `0.9892 [0.9785, 1.0044]` | `1.0000` |
| `f2_inv_avx2_mtf_l16` | `339.7` | `1.1337 [1.1150, 1.1466]` | `1.1484 [1.1309, 1.1518]` |
| `f3_inv_avx2_mtf_l24` | `340.7` | `1.1241 [1.1092, 1.1466]` | `1.1373 [1.1260, 1.1513]` |
| `f4_inv_avx2_mtf_l32` | `347.0` | `1.1498 [1.1328, 1.1703]` | `1.1628 [1.1500, 1.1722]` |
| `f5_inv_fused_safe_mtf_l16` | `468.3` | `1.5449 [1.5402, 1.5785]` | `1.5638 [1.5483, 1.5859]` |
| `f8_shipped_scalar_mtf_open` | `445.5` | `1.4828 [1.4659, 1.4947]` | `1.4866 [1.4790, 1.5045]` |

### Peak Kernel Scratch Memory (`data/stage2_peakmem_heldout.tsv`)

| Arm | Max kernel bytes | Max KiB | Delta vs `c1_matched_fwd` |
|---|---:|---:|---:|
| `c1_matched_fwd` | `1,093,348` | `1,067.7` | `+0.0 KiB` |
| `v1a_inv_reread` | `1,073,392` | `1,048.2` | **`-19.5 KiB`** |
| `v1b_inv_thinbuf` | `1,645,264` | `1,606.7` | `+539.0 KiB` |
| `v1d_inv_thinbuf_u8` | `1,820,244` | `1,777.6` | `+709.9 KiB` |
| `v2_inv_lim24_u8` | `1,937,488` | `1,892.1` | `+824.4 KiB` |
| `v2_inv_lim32_u8` | `2,061,632` | `2,013.3` | `+945.6 KiB` |

## 4. Reusable Capabilities & Next Actions

- **Reusable exact operation:** `src/open/bwd_lanes.rs` — zero-reversal right-aligned 4-lane backward bounded-slab emitter (`<= 80 KiB/worker`, `#![forbid(unsafe_code)]`, `78,000+` verified checks) matching shipped forward `lanes::walk` within `+2.1% Ir` and `+1.1%` 256 KiB L2 read misses. Reusable by any future `LF`-direction Open or run-space consumer without paying byte-reversal cost.
- **Scoped obstruction:** Eliminating `OutQ16` via `L`-order inverse-LF run-by-run wiring (`edges_bwd[j] = Phi(pi_ret(j))`) is decisively slower (`1.112x–1.277x` CPU, `+47%` `Pass1 + Wire` `Ir`) because `OutQ16`'s transposition amortises `Wire` over `~1,500`-row bands (`45.3 M Ir`) whereas `L`-order wiring pays per-run dispatch across `~7.5M` tiny thin runs (`310.9 M Ir`).
- **No production edit or i9 workstation run warranted** for `inverse-lf-open-wiring`; next eligible path to cut `Pass1`'s `289 M Ir` record-scan work is SIMD-fused `front_avx2 -> OutQ16` or upstream band-space representations that avoid `edges[m]`.
