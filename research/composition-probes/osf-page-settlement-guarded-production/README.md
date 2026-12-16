# Guarded Production Transfer of Earned OSF Page Settlement & `SelfDesc16` Direct-Page Composition

- **Investigation:** `decoder-composition--osf-page-settlement-guarded-production`
- **Base (`origin/master`):** `9a8eecd7db23414e8abb05f2669be5d58621fcd5` (post-0.5.29, post-`#3468` 4–7T lazy `OpenCells` default)
- **Protocol:** [`PROTOCOL.md`](PROTOCOL.md) (frozen before measurement)
- **Cooperative i9 registration:** [`bench/cooperative/bench-osf-settled-guarded-i9.json`](../../../bench/cooperative/bench-osf-settled-guarded-i9.json)
- **Safety:** `#![forbid(unsafe_code)]` on all new modules (`page_cursor.rs`, `selfdesc16.rs`, `live_stock.rs`); zero new `unsafe`, zero TLS, zero global atomics, zero corpus grants, zero edits to root `src/`, `Cargo.toml`, `Cargo.lock`, or `bench/workstation-queue.txt`.

## 1. Architecture & Guard Hardening

This investigation transfers `#3473`'s physical i9 winner (`0.97424 [0.96671, 0.98183]` vs stock on Wikidata ×4 10T unpinned) and `#3489`'s grant-free worker-local 8 KiB settlement cursor into a guarded production-quality candidate, and evaluates its 2×2 factorial composition with `#3492`'s safe `SelfDesc16` direct-page `movups` speller:

1. **Guarded Earned 8 KiB OSF Page Settlement (`settle` — `page_cursor.rs`, `live_stock.rs`):**
   - Clean `InverseBwt::invert_runs_settled` returning `InvertOutcome { Failed, Raw, Settled(u32) }`, implemented on `OpenCells` (covering `OpenCells`, `LazyOpenCells`, `ForcedOpenCells`) and forwarded by `SeqRouted`.
   - Borrows `&mut s.rle_runs` directly from worker `Scratch` (eliminating `#3473`'s per-block `Vec<Run>` heap allocation — 932 fewer allocations per Wikidata ×4).
   - **`paused` safe-top rescan guard:** once a run expansion hits `end > safe_top` before tape evacuation, `Cursor` sets `paused = true` and skips `find_runs` until evacuation clears `top` to `None`, preventing quadratic rescanning on expansion-heavy blocks.
   - **Exact fallback bounds:** off-cycle thick strips (`raw != n`), clamped words (`raw > n`), `2 * n` expansion cap (mirroring `rle::unrle_in_place`), and trailing unfinished quartets (`ErrorKind::RunUnfinished`) return `Retry` and replay cleanly from intact `&s.runs`.
2. **Safe `SelfDesc16` Direct-Page `movups` Spelling (`selfdesc` — `selfdesc16.rs`):**
   - Packs short word lengths (`1..=15`) into `slot16[w][15]` (`&[u8; 16]` by reference -> single 16B XMM `movups` load/store, zero `lens` array), separates `len >= 16` into `long_spans` via seal-time `TAG_LONG = 1 << 23` remap (within `Band`'s 24-bit code field), reads pages directly via `out.split_at_mut(safe_top)` (zero 512 B `cur_buf`), uses `[u8; 4112]` ZBC window (`off & 4095`), packs evacuated suffix `2×u16` per `u32`, and inlines `<=64 B` `movups` LONG copies.
3. **Composed (`composed` = `settle + selfdesc`):**
   - `spell_selfdesc16_settled` runs `SelfDesc16` direct-page `movups` spelling straight into the L1d-hot 8 KiB `Cursor` settlement frontier, with packed `2×u16` evacuation for the remaining ~8% suffix.

## 2. Gate-0 Verification (100% PASS)

- **Unit & integration tests:**
  - `settle`: `68/68` `lib` (`open::`, `page_cursor::`, `rle::`, including exhaustive binary seams `n=0..=13`, page-tail growth `e in [0,1,2,6,193,255]`, `safe_top` pause/resume, `2*n` cap retry).
  - `selfdesc`: `65/65` `lib` (`open::`, `rle::`; caught and fixed `TAG_LONG` 24-bit `Band` assertion on first test pass).
  - `composed`: `68/68` `lib` + `28/28` integration tests (`tests/decode.rs`, `tests/read_api.rs`, `tests/cells.rs`, `tests/cells_default.rs`, `tests/lazy_workers.rs`).
- **Byte/CRC/hash parity:** `180/180` valid corpus × route checks (`wikidata`, `wikidata_x4` hash `0bb184f44d120804` / `838,800,784 B`, `text`, `runs`, `records`, `random`, `pattern`, `onebyte` across `mibz2-inmem-lent`, `mibz2-inmem`, `mibz2-mem-lent`, `mibz2-whole`, `mibz2-oneshot` at `T=1,2,4`).
- **Malformed-input parity:** `80/80` checks across 10 adversarial/corrupted streams × 2 routes × 4 arms — `0` mismatches in `(is_err, err_kind, err_block)`.

## 3. Stage 1: Deterministic Callgrind 2×2 Factorial (`--LL=2097152,16,64`)

### `w00.bz2` (37 Wikidata blocks, 19.8 MB decoded, `T=4` `#3468` OpenCells, `mibz2-inmem-lent`)

| Arm | `Ir` | `ΔIr vs stock` | `Dr` | `Dw` | `D1mw` | `DLmr` | `DLmw` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `stock` | 318.60M | 0.00% | 69.48M | 55.67M | 1.208M | 0.741M | 0.807M |
| `settle` | 305.56M | **-4.09%** (-13.04M) | **55.60M (-20.0%)** | **41.27M (-25.9%)** | 1.224M | **0.491M (-33.7%)** | 0.826M |
| `selfdesc` | 302.39M | **-5.09%** (-16.21M) | 69.26M (-0.3%) | 54.21M (-2.6%) | 1.163M | 0.806M | **0.758M (-6.1%)** |
| **`composed`** | **290.26M** | **-8.90%** (-28.34M) | **55.51M (-20.1%)** | **41.00M (-26.4%)** | 1.195M | **0.530M (-28.5%)** | **0.800M (-0.9%)** |

- **Orthogonality confirmed:** `composed` captures **96.9%** of the exact sum of `Ir` reductions (`-28.34M` vs `-29.25M`) while retaining `settle`'s `-20.1%` reads, `-26.4%` writes, and `-28.5%` LL read misses and cutting `DLmw` below `stock`.
- **`w00.bz2` `mibz2-whole` (`decode_parallel`, `T=4`):** `settle` cuts `Ir` `341.16M -> 330.61M (-3.09%)`, `Dr` `88.40M -> 74.26M (-16.0%)`, `Dw` `78.18M -> 63.30M (-19.0%)`, and `DLmr` `1.189M -> 0.799M (-32.8%)` — confirming worker-side settlement survives complete contiguous output allocation and assembly intact.
- **`runs.bz2` guard (`mibz2-inmem-lent`, `T=4`):** `stock` `7.67M Ir` vs `settle` `7.82M (+1.95%)`, `selfdesc` `7.88M (+2.7%)`, `composed` `8.00M (+4.3%)`, with identical cache misses (`D1mw=0.055M, DLmr=0.082M, DLmw=0.052–0.053M`) — confirming zero quadratic rescan or expansion blowup.

## 4. Stage 2: Paired VM Diagnostic Screen (`default` release `lto = "fat"`, 2-vCPU Xeon VM)

*VM evidence is engineering diagnostic only (wall times include shared-host runqueue wait under concurrent peers; CPU time isolates execution). No physical i9 speed claim is made here.*

| Workload (`T=4`) | `settle/stock` CPU [95% CI] | `selfdesc/stock` CPU [95% CI] | `composed/stock` CPU [95% CI] | `composed/settle` CPU [95% CI] | Interaction CPU | RSS `composed/stock` |
| --- | --- | --- | --- | --- | --- | ---: |
| **Wikidata ×4 `decode_parallel` (`mibz2-whole`, n=5)** | **0.9743** [0.9448, 1.0047] (5/5) | **0.9671** [0.9363, 0.9990] (5/5) | **0.9407** [0.9077, 0.9749] (5/5) | **0.9656** [0.9494, 0.9820] (5/5) | **0.9984** [0.9567, 1.0419] | 1.0007× (881.4 MiB) |
| **Wikidata ×4 `BzReader::parallel_in_memory` (`lent`, n=5)** | 0.9907 [0.9638, 1.0184] (3/5) | **0.9655** [0.9374, 0.9944] (5/5) | 0.9631 [0.8908, 1.0414] (4/5) | 0.9721 [0.9116, 1.0367] (4/5) | 1.0069 [0.9613, 1.0547] | 1.0022× (91.9 MiB) |
| `records` guard (`lent`, n=3) | 0.9810 [0.9176, 1.0488] (2/3) | 0.9572 [0.8586, 1.0670] (3/3) | 0.9661 [0.9161, 1.0188] (3/3) | **0.9848** [0.9709, 0.9990] (3/3) | 1.0289 | 0.9875× |
| `random` guard (`lent`, n=3) | 1.0234 [0.9270, 1.1298] (1/3) | 1.0054 [0.9516, 1.0622] (1/3) | 1.0100 [0.8698, 1.1729] (1/3) | 0.9870 [0.9059, 1.0752] (1/3) | 0.9817 | 0.9780× |
| `runs` guard (`lent`, n=3) | 1.0239 [0.9562, 1.0963] (1/3) | 1.0261 [0.8633, 1.2197] (1/3) | 1.0286 [0.9786, 1.0811] (0/3) | 1.0046 [0.9654, 1.0454] (1/3) | 0.9790 | 1.0087× |
| **`text` guard (`lent`, n=3) — caution preserved** | **0.9794** [0.9097, 1.0546] (2/3) | **1.0578** [1.0505, 1.0652] (0/3) | 1.0204 [0.9362, 1.1121] (1/3) | 1.0418 [0.9330, 1.1632] (1/3) | 0.9848 | 1.0235× |

**Key negative/caution finding preserved:** on `text.bz2`, `settle` alone is cleanly neutral-to-positive (`0.9794` CPU, `-2.8 MiB` RSS), whereas `selfdesc` alone regresses `+5.78%` CPU (`1.0578 [1.0505, 1.0652]`, `0/3`), likely from eager `SelfDesc16::default()` allocation or code-layout shift when `OpenCells` refuses `text` blocks (`r/n >= 0.28`). Therefore, the physical i9 comparison explicitly measures **both** `settle` alone and `composed` against `stock` across `wikidata ×4` and all three pinned guard corpora (`text`, `runs`, `random`), with `score.py` choosing `ADVANCE-COMPOSED`, `ADVANCE-SETTLE`, `GUARD-CONFLICT`, `MEMORY-CONFLICT`, `RETIRE`, or `UNRESOLVED`.

## 5. Post-0.5.31 Direct-Placement Wiring & Verification (`41a986bd0`, baseline `682f189a8`)

On `0.5.31` (`origin/master` `682f189a8`), `mibz2::decode_parallel` on the physical i9-10900K at `10T` unpinned dispatches through `src/placed/contiguous.rs` (`budget::attempt_budget`), not `decode_owned`. Step 9 of `stage.py` wires `invert_runs_settled` directly into `src/placed/contiguous.rs` (`Buffer.settled_crc`, `Decoder::plan`, `Buffer::finish`, `#![forbid(unsafe_code)]`, zero new `unsafe`): for settled Open blocks, `Decoder::plan` skips the full-block `rle::plan` rescan and `Buffer::finish` reduces to a single `dst.copy_from_slice(&self.pre)` (skipping branchy RLE1 expansion and cold-destination CRC32).

- **Direct-placement & full test verification (zero warnings, zero `unsafe`):**
  - `composed` staged on `682f189a8`: `89/89` lib tests (`placed::contiguous::*` including new `settled_plan_and_finish_hits_open_blocks_and_matches_exact`, `page_cursor::*`, `open::*`, `rle::*`; 5 stock white-box ignored) + `27/27` integration tests (`tests/decode.rs` 14/14, `tests/read_api.rs` 7/7, `tests/service_default.rs` 4/4, `tests/cells_default.rs` 1/1, `tests/lazy_workers.rs` 1/1).
  - `settle` staged on `682f189a8`: `24/24` `placed::contiguous` + `page_cursor` tests PASS (including `settled_plan_and_finish_hits_open_blocks_and_matches_exact`).
  - `selfdesc` staged on `682f189a8`: `77/77` `placed::contiguous` + `open` tests PASS.
- **Symbol & live 6-arm parity verification (`child.sh` cached fat-LTO binaries):**
  - Exact feature separation with identical `vzeroupper=23`: `stock-child` (`page_cursor=0, selfdesc16=0`), `settle-child` (`page_cursor=1, selfdesc16=0`), `selfdesc-child` (`page_cursor=0, selfdesc16=6`), `composed-child` (`page_cursor=1, selfdesc16=8`).
  - `24/24` live 10T executions across `text.bz2` (`fc777964fd9417b8`), `runs.bz2` (`2327458fba6bc7db`), `random.bz2` (`bb2c86aa2b3fdab2`), and `records.bz2` (`077c6c54f38afda7`) matched byte counts and `EXPECTED_HASH` across all 6 cooperative arms.
- **Deterministic Callgrind 2×2 check (`--LL=2097152,16,64`, `T=4` `whole`, post-lazy `SelfDesc16::default()`):**
  - Multi-block Open-admitted JSON stream (`3.555 MB` decoded): `settle` `Ir -1.79%`, `Dr -3.43%`, `Dw -4.56%`, `DLmr -20.91%`; `selfdesc` `Ir -3.21%`, `DLmr +24.34%`; **`composed` `Ir -6.81%`, `Dr -7.83%`, `Dw -5.24%`, `DLmr -6.74%`** — demonstrating super-additive instruction reduction (`-3.71%` incremental `Ir` over `selfdesc` alone) and eliminating `selfdesc`'s LL read-miss increase (`246.2K -> 184.6K`, `-25.0%` vs `selfdesc`).
  - `text.bz2` guard after lazy `SelfDesc16::default()`: `composed-whole` `Ir +0.70%`, `Dr -2.93%`, `Dw -3.35%`, `DLmw -0.63%`.

## 6. Frozen Physical i9 Cooperative Comparison (`bench-osf-settled-guarded-i9`)

- **Plan:** `bench/cooperative/bench-osf-settled-guarded-i9.json` (schema 2, `comparative-development`, baseline `a264d6e965dd982982eafc67d75472ea60091b70` post-0.5.31, candidate `e62bec469166517e82e12e00493c13febac7e195`, registration digest `17fcc16136d1b65635856af9c29fff3c5b93142a38e4e11021dce8ec06140f36`, `2` batches × `8` paired rounds = `16` pairs, `1` warmup/batch, `batch_seconds = 1200`, `budget_seconds = 2400`, `investigation_budget_seconds = 2400`).
- **Grid:** `6` arms (`{stock,settle,selfdesc,composed}-whole` + `{stock,composed}-lent`) × `10T` unpinned × `4` pinned corpora (`wikidata.bz2` ×4 in-memory `838,800,784 B`, `text.bz2`, `runs.bz2`, `random.bz2`) = `24` cells/round (`216` invocations/batch, `~454 s` settle/prespin + `~50 s` settle/decode + shared-target 4-arm cold build on batch 0, safely within `batch_seconds = 1200`).
- **Pre-queue verification on `e62bec469` (merged `a264d6e96`, conflict-free, zero warnings, zero `unsafe`):**
  - Staged Rust tests: `composed` `91/91` lib (`23/23` `placed::contiguous::*` including `settled_plan_and_finish_hits_open_blocks_and_matches_exact` and `settled_buffer_reuse_mixed_blocks_and_high_expansion_retry`, `3/3` `page_cursor::*`, `56/56` `open::*` [5 stock white-box ignored], `9/9` `rle::*`) + `27/27` integration (`decode`, `read_api`, `service_default`, `cells_default`, `lazy_workers`); `settle` `26/26` (`placed::contiguous` + `page_cursor`); `selfdesc` `77/77` (`placed::contiguous` + `open`).
  - Compiled-child validation & symbol audit (`validate.py` PASS on both batches, `11/11` `test_score.py` including end-to-end synthetic `verify()` bundle and i9 topology/quota refusal tests): `child.sh` (`bd387b1597559ded2d57fe319093c77b8bf443f87b82a46e71b7a17ba1610738`) enforces 4 distinct compiled binary SHA-256 digests with clean symbol separation (`stock-child`: `page_cursor=0, selfdesc16=0, live_out_u16_v2=0`; `settle-child`: `1, 0, 1`; `selfdesc-child`: `0, 6, 0`; `composed-child`: `1, 8, 1`) and passes `18/18` live 10T guard-corpus parity + timing-span (`read_s`, `api_s`, `verify_s`, `last_byte_s`) checks across `text.bz2`, `runs.bz2`, and `random.bz2`.
  - Scorer hardening (`score.py`): extracts `Path(s["file"]).stem` against registered `m["files"]`, enforces unrestricted 10-core/20-CPU unlimited-quota i9 topology and `-whole` `verify_s` timing bounds, freezes `score.py`/`test_score.py` in `carry()`, and requires `composed/selfdesc` `api_s` CI upper bound `< 1.0`, non-adverse `composed/selfdesc` whole wall, and non-adverse `composed/stock` lent `api_s` and wall for `ADVANCE-COMPOSED`, with non-masking fallbacks to `ADVANCE-SELFDESC` and `ADVANCE-SETTLE`.
- **Next step (superseded below):** see §7 Disposition.

## 7. Disposition — Withdrawn Without i9 Execution (16 December 2026, Conserves 40 min i9 Time)

Following independent review `6380772631` at `bbb035ef60b2` (which caught that `.just/bench.just`'s `validate-bench-osf-settled-guarded-i9` broke `ab-recipe-validation` against post-`#3577` `origin/master`), we evaluated whether repairing and spending `2,400 s` (40 min) of physical i9 time on `bench-osf-settled-guarded-i9` — or registering a separate incremental safe-`SelfDesc16`-over-`#3577` comparison — would answer an open physical question. **The registered question is already physically answered, so the unexecuted recipe is withdrawn (`withdrawn.json`) and its `.just/bench.just` validator removed to conserve physical i9 capacity:**

1. **8 KiB local OSF page settlement + `src/placed/contiguous.rs` `Buffer.settled_crc` is already physically confirmed and shipped in stronger form:** `#3491` (`bench-direct-spell-fused-clmul-i9`, pin `1f18fc89`, delta `2026-12-16-direct-spell-fused-clmul-readback.md`) measured both unfused 8 KiB local settlement (`160.40 ms`, `0.9402`, CPU `1.0005`) and fused AVX2/CLMUL 8 KiB local settlement (`159.92 ms`, `0.9307 [0.9206, 0.9408]`, `5.245 GB/s`, CPU `0.9363`) over 0.5.31 on physical i9 Wikidata ×4 10T unrestricted. `#3577` (`631ac4bf1`) ported direct-page spelling + fused 8 KiB local settlement (`PageSettlement<'a, true>` + `Buffer.settled_crc`) to production `origin/master`, and `#3586` (`cd3232e34`, pin `aef9da47f400`, delta `2026-12-16-direct-spell-port-x4-readback.md`) confirmed the shipped build at **`170.8 -> 160.7 ms` (`0.9363 [0.9246, 0.9481]`, `5.22 GB/s`), wall `0.9595`, CPU `0.9383`, RSS `0.9984`**.
2. **Safe `#3492 B3_movups` `SelfDesc16` on 0.5.31 direct placement is already physically answered (`HOLD`) and slower than `#3577`'s shipped direct-page speller:** `#3502`/`#3567` (`bench-cross-stage-spell-direct-i9`, pin `00c6424c7273`, delta `2026-12-16-cross-stage-spell-direct-readback.md`) ran this exact `SelfDesc16` mechanism (`slot16`, `cut_long`, 4112B `off & 4095` window) on 0.5.31 direct placement on physical i9 Wikidata ×4 10T unrestricted: **`FINAL VERDICT: HOLD`** (`170.68 -> 168.65 ms`, `0.9882 [0.9843, 0.9921]` API, wall `0.9906 [0.9805, 1.0009]` not established, `text` regression `1.0429`). On the same 0.5.31 direct placement, `#3491`'s `direct` speller (`spell_codes_until_long`, now shipped in `#3577`) achieved **`170.67 -> 167.09 ms` (`5.020 GB/s`)** — ~1.56 ms faster without `text` regression.
3. **No `#3577` control and no justified standalone incremental safe-`SelfDesc16`-over-`#3577` run:** `bench-osf-settled-guarded-i9` tests 4 arms against pre-`#3577` 0.5.31 (`a264d6e965dd`) with no `#3577` control, pairing the slower speller (`SelfDesc16` vs `#3491` `direct`) with unfused settlement (CPU `1.0005` vs `#3577` fused CLMUL CPU `0.9363`). A win over 0.5.31 alone cannot establish a gain over `#3577` (0.5.32), and `#3501` (`bench-packed-quantum-uninit-spell-i9`) already tests zero-hash `SelfDesc16 + InlineLong` (without the safe `& 4095` window overhead) composed with `PackedQuantumV4 + UninitOut + ord_regw_pre` directly on top of `#3577`.
4. **Preserved reference artifacts:** This directory retains the `#![forbid(unsafe_code)]` reference implementation (`page_cursor.rs`, `selfdesc16.rs`, `live_stock.rs`), the `paused: bool` safe-top rescan guard in `page_cursor.rs` (an adversarial high-expansion edge-case guard not yet present in `#3577`'s `PageSettlement::settle`, worth considering if high-expansion deferral ever matters), all Callgrind/VM results, and the unexecuted cooperative plan (`withdrawn.json`, pinned at `bbb035ef60b2`). Zero edits to `src/`, `.just/bench.just`, `bench/cooperative/`, `Cargo.*`, or `bench/workstation-queue.txt`.

