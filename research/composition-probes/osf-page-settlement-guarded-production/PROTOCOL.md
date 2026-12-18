# Pre-Data Protocol: Guarded Production Transfer of Earned OSF Page Settlement & `SelfDesc16` Direct-Page Composition

- **Investigation:** `decoder-composition--osf-page-settlement-guarded-production`
- **Base commit (`origin/master`):** `9a8eecd7db23414e8abb05f2669be5d58621fcd5` (post-0.5.29, post-`#3468` 4–7T lazy `OpenCells` default)
- **Draws on:**
  - `#3473` (`research/composition-probes/osf-page-settlement`): physical i9 win `0.97424 [0.96671, 0.98183]` vs stock (`134.425 ms` / `6.240 GB/s`, `0.99886` RSS) on Wikidata ×4 10T unpinned pooled lent reader.
  - `#3489` (`2026-12-15-osf-commit-frontier.md`): grant-free, TLS-free, 100%-safe worker-local 8 KiB cursor (`0.9981` vs `#3473`).
  - `#3492` (`width-stratified-swar-osf-spell` `B3_movups`): 100%-safe `SelfDesc16` (`[u8; 16]` with byte-15 length, zero `lens` table, zero `cur_buf`, `[u8; 4112]` ZBC window, `2×u16` packed evacuation, inline `<=64 B` `movups` LONG copy).
  - `#3437` (`pool-ideal-delivery`): physical i9 `CE` (construction + emission + RLE1/CRC) priority zone (`65.2%` instructions on Wikidata ×4).

## 1. Bounded Question

Can transferring `#3473`/`#3489` earned 8 KiB OSF page settlement into a guarded, zero-TLS, zero-grant, 100%-safe production candidate on post-`#3468` master — independently and composed in a 2×2 factorial with 100%-safe `SelfDesc16` direct-page `movups` spelling (`#3492`) — remove two independent physical costs without losing the gains of either constituent, survive both public pooled scheduling (`BzReader::parallel_in_memory`, `BzReader::parallel`) and complete contiguous whole-output (`decode_parallel`, including allocation, verification, and final consumption) on Wikidata ×4, and preserve zero regression across all four off-Wikidata guard corpora (`text`, `runs`, `records`, `random`) plus full byte/CRC/malformed/rebuild parity?

## 2. Exact 2×2 Factorial Arms (all `#![forbid(unsafe_code)]`, separate production-compiled binaries)

| Arm | Earned 8 KiB OSF Page Settlement | `SelfDesc16` Direct-Page `movups` | Description |
| --- | :---: | :---: | --- |
| `stock` (`S`) | No | No | Unmodified `origin/master` (`9a8eecd7`, post-`#3468`) |
| `settle` (`A1`) | **Yes** | No | Guarded worker-local 8 KiB settlement cursor borrowing `Scratch.rle_runs` (`paused` safe-top rescan guard + `2*n` expansion bound + clean stock retry), stock `inline16`+`lens` speller |
| `selfdesc` (`A2`) | No | **Yes** | `SelfDesc16` seal + `spell_page_m2` zero-`cur_buf` 16B `movups` speller + packed `2×u16` evac + inline `<=64 B` LONG copy, stock `rle::unrle_in_place` |
| `composed` (`A12`) | **Yes** | **Yes** | Guarded 8 KiB OSF page settlement + `SelfDesc16` direct-page `movups` spelling + packed `2×u16` evac |

## 3. Exactness & Safety Contract (Gate 0 — must pass 100% before any timing)

1. `#![forbid(unsafe_code)]` on every new module (`page_cursor.rs`, `selfdesc16.rs`); zero new `unsafe` anywhere in the patch.
2. Full library & integration test suite (`cargo test --lib` + `tests/decode.rs` + `tests/read_api.rs` + `tests/pipelined.rs` + `tests/cells.rs` + `tests/cells_default.rs` + `tests/lazy_workers.rs`), including:
   - Exhaustive binary seam tests (`n = 0..=13` at every cut and byte-by-byte),
   - Page-tail RLE1 growth tests across `e in [0, 1, 2, 6, 193, 255]`,
   - Safe-top `paused` + post-evacuation resume tests,
   - `2*n` expansion bound retry, trailing `RunUnfinished` retry, off-cycle thick strip retry, and clamped word retry.
3. Byte-exact & CRC-exact parity (`hash` + byte count) against `stock` across:
   - `wikidata.bz2` (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) and `wikidata_x4.bz2` (`0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`),
   - Guard corpora: `text.bz2`, `runs.bz2`, `records.bz2`, `random.bz2`, `pattern.bz2`, `onebyte.bz2`,
   - Across `BzReader::parallel_in_memory`, `BzReader::parallel`, `decode_parallel`, and `decode` (1T).
4. Malformed-input `ErrorKind` parity across truncated, bad-magic, bad-block-CRC, bad-stream-CRC, bad-`orig_ptr`, and trailing unfinished RLE1 quartet streams.

## 4. Measurement Protocol (Stage 0 Census + Stage 1 Deterministic Callgrind + Stage 2 Dual-Build Paired VM Screen)

1. **Stage 0 Guard & Retry Census:** count Open blocks admitted, settled cleanly, `paused` hits, `retry` fallbacks, evacuated codes, and `out` resizes on `wikidata.bz2`, `text.bz2`, `runs.bz2`, `records.bz2`, `random.bz2`, and `pattern.bz2`. Any non-trivial retry rate on a guard corpus triggers a targeted guard refinement before final scoring.
2. **Stage 1 Deterministic Microarchitectural Counters (Valgrind Callgrind, `--cache-sim=yes --branch-sim=yes --LL=2097152,16,64`):**
   - Measure `Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`, `Bi`, `Bim` across all 4 arms on a representative subset of Wikidata Open blocks (and `runs.bz2` / `text.bz2`) under `decode_parallel` and `BzReader::parallel_in_memory`, quantifying exact instruction/write/cache-miss additivity free of shared-VM jitter.
3. **Stage 2 Dual-Build Paired VM Screen (`default` AND `JCC-32B`):**
   - Interleaved paired fresh-process rounds (recording `api_s`, `wall`, `cpu`, `user_s`, `sys_s`, `rss_kb`, exact hash) across:
     - `wikidata_x4.bz2`: `pool_in_memory` (`2T`, `4T` — exercising `#3468` 4–7T OpenCells!), `bz_parallel` (`2T`, `4T`), and `decode_parallel` (`2T`, `4T`, complete contiguous `Vec<u8>` including allocation, verification, and final consumption).
     - Guard corpora (`text.bz2`, `runs.bz2`, `records.bz2`, `random.bz2`): `pool_in_memory` and `decode_parallel` (`2T` / `4T`).
   - All VM timings are engineering diagnostics only; no physical i9 speed claim is made without i9 evidence.

## 5. Pre-Data Decision & Promotion Rules

- **Stage 2 VM Advance Rule (for preparing the frozen physical i9 cooperative comparison):**
  - `settle` is already physical-i9 proven on Wikidata ×4 (`#3473`); it advances to the guarded multi-corpus i9 comparison provided it passes Gate 0 (100% parity + tests), shows zero retry/regression blowup on `runs`/`text`/`records`/`random` (guard ratio CI lower bound `<= 1.02`, Callgrind `Ir`/`Dw` non-regressive), and keeps RSS `<= 1.02×`.
  - `composed` (`settle + selfdesc`) advances alongside `settle` in the i9 screen if and only if:
    1. Gate 0 passes 100% (including all unit/integration/malformed tests),
    2. Callgrind shows clear additive `Ir` and `Dw`/`D1mw`/`DLmw` reduction over BOTH `stock` and `settle` (`composed < settle < stock`),
    3. Dual-build (`default` AND `JCC-32B`) VM paired Wikidata ×4 ratios satisfy `composed/stock < 1.0` with `composed/settle <= 1.0` (consistent across both builds, no `JCC-32B` reversal), and
    4. Guard corpora (`text`, `runs`, `records`, `random`) and RSS (`<= 1.02×`) show no established regression.
  - If `composed` fails to beat `settle` (or regresses on `JCC-32B` or any guard), preserve the negative finding in full and advance guarded `settle` alone to the i9 comparison.
- **Physical i9 Cooperative Registration (`bench/cooperative/bench-osf-settled-guarded-i9.json`):**
  - Prepared strictly under `bench/cooperative/LIFECYCLE.md` (schema 2, `comparative-development`, bounded budget, `stage.py` + `child.sh` + `score.py` + `test_score.py`), measuring `stock`, `settle`, and (if advanced) `composed` on physical i9 across **Wikidata ×4** (`BzReader::parallel_in_memory` 10T unpinned AND `decode_parallel` 10T unpinned AND 5T pinned `#3468` OpenCells) plus guard corpora (`text`, `runs`, `records`, `random`)!
  - Independent exact-head review (`Verdict: FIT TO QUEUE`) is requested before any queue row or ready signal; zero edits to root `src/` or `bench/workstation-queue.txt`.

## 6. Pre-Queue Review-Remediation Addendum (15 December 2026, before any i9 run)

Following independent review `PRR_kwDOVZCza88AAAABexpCfA` (`NOT FIT TO QUEUE` at `7acc879b8208`, instance `33604abf614029c8`), the pre-queue harness, budget, and scorer are amended cleanly before any physical i9 execution:

1. **`ab` validation handshake & CI gate:** `child.sh` now implements `validate --arms <arm>` (compiling the three staged fat-LTO `ab` binaries once into a `rustc -vV` + `RUSTFLAGS`-stamped cache and delegating `validate` and `child` to the verified binary), and `.just/bench.just` declares `validate-bench-osf-settled-guarded-i9` (`validate.py`) for `bench/ab_recipe_ci.py` / CI `ab-recipe-validation`.
2. **Batch budget & thread grid alignment:** `bench-osf-settled-guarded-i9.json` trims the unused `5T` cells (keeping `10T` unpinned, which `score.py:decision()` evaluates) and raises `batch_seconds` to `1200` (`budget_seconds = 2400`, `investigation_budget_seconds = 2400`, `2` batches × `8` measured rounds + `1` warmup = `216` invocations/batch, `~454 s` settle/prespin + `~30 s` initial settle + `~20 s` decode + `~120–180 s` cold build on batch 0, well inside `1200 s`).
3. **Scorer non-masking fallback:** `score.py:decision()` evaluates `settle` before returning a `composed`-only `GUARD-CONFLICT`/`MEMORY-CONFLICT`, so a `composed` guard regression (anticipated by the VM `text.bz2` caution) never masks a clean `ADVANCE-SETTLE` result.
4. **Lazy `SelfDesc16::default()` & VM scope disclosure:** `SelfDesc16::default()` now allocates zero bytes until `reset_for_block()` runs on an admitted Open block (eliminating the 32 KiB per-worker eager allocation on non-Open corpora such as `text.bz2`). VM Stage 2 ran `default` builds only (no `JCC-32B` VM pass was archived); physical i9 `comparative-development` execution of both `settle` and `composed` against `stock` across `wikidata` ×4 and all three guards (`text`, `runs`, `random`) serves as the authoritative measurement before any adoption work.

## 7. Post-0.5.31 Direct-Placement & 2×2 Whole-Output Factorial Addendum (16 December 2026, before any i9 run)

After `0.5.31` merged `#3528` / `#3529` direct placement (`src/placed/contiguous.rs`), `mibz2::decode_parallel` on the physical i9-10900K at `10T` unpinned routes through `placed::contiguous::budget::attempt_budget` rather than `src/lib.rs` `decode_owned`. Without hooking `placed::contiguous.rs`, `settle-whole` would not execute page settlement on 0.5.31 `decode_parallel`, and the prior 6-arm grid (`{stock,settle,composed}-{lent,whole}`) omitted a `selfdesc-whole` arm needed to separate settlement's incremental contribution from `SelfDesc16` spelling alone. Before any physical i9 execution, the registration is updated on post-0.5.31 baseline `682f189a82e3dad5a4899b9e09965ac04320da85`:

1. **Direct-placement settlement wiring (`stage.py` step 9 -> `src/placed/contiguous.rs`, `#![forbid(unsafe_code)]`, zero new `unsafe`):** `Buffer` adds `settled_crc: Option<u32>`. `Decoder::plan` invokes `s.inverse.invert_runs_settled(&s.runs, n, ptr, &mut buf.pre, &mut buf.runs, k)`; on `InvertOutcome::Settled(sum)` with `sum == b.crc`, it skips the full-block `rle::plan` rescan entirely and `Buffer::finish` reduces to a single `dst.copy_from_slice(&self.pre)` (skipping branchy RLE1 expansion and the cold-destination CRC32 pass). Any CRC mismatch, `Retry`, or non-Open block falls back cleanly to exact stock `rle::plan` / `decode_parallel_shaped` error reporting.
2. **Exact 2×2 whole-output factorial + lent parity (`6` arms, unchanged `216` invocations/batch):** `bench-osf-settled-guarded-i9.json` replaces `{settle-lent}` with `selfdesc-whole`, measuring `{stock,settle,selfdesc,composed}-whole` (public Rust `decode_parallel` returning all `838,800,784` B on Wikidata ×4 at `10T` unpinned on top of 0.5.31 direct placement) plus `{stock,composed}-lent` (`BzReader::parallel_in_memory`). `child.sh` builds all four staged fat-LTO `ab` binaries sharing one Cargo `--target-dir` and SHA-256 verifies all four in `manifest` before every `exec`.
3. **Incremental-settlement frozen decision rule (`score.py`, `8/8` `test_score.py`):** primary decision evaluates `("wikidata", 10)` `whole`:
   - `ADVANCE-COMPOSED`: `composed/stock` `api_s` `<= 0.97` (`hi < 1.0`), **`composed/selfdesc` `api_s` `hi < 1.0`** (established incremental gain from settlement over spelling alone), `composed/settle` `api_s` `hi < 1.0`, non-adverse `composed-whole` and `composed-lent` wall, and all guards (`wall lo <= 1.02`) + RSS (`<= 1.05×`) clear.
   - `ADVANCE-SELFDESC`: evaluated without masking if `composed` fails the incremental check or a guard, requiring `selfdesc/stock` `api_s` `<= 0.97` (`hi < 1.0`), non-adverse `whole` wall, and all `selfdesc-whole` guards + RSS clear.
   - `ADVANCE-SETTLE`: evaluated without masking if neither `composed` nor `selfdesc` clears, requiring `settle/stock` `api_s` `<= 0.98` (`hi < 1.0`), non-adverse `whole` wall, and all `settle-whole` guards + RSS clear.
   - Otherwise `MEMORY-CONFLICT` / `GUARD-CONFLICT` / `RETIRE` (all three `api_s lo > 0.98`) / `UNRESOLVED`.

## 8. Pre-Queue Scorer, Topology & Harness Hardening Addendum (16 December 2026, before any i9 run)

After merging current `origin/master` (`a264d6e965dd982982eafc67d75472ea60091b70`, resolving `.just/bench.just` with `#3570`/`#3502`/`#3491`; zero diff in `src/`, `Cargo.*`, or cooperative harness modules), an end-to-end bundle audit before queueing identified and fixed four pre-run defects in candidate `e62bec469166517e82e12e00493c13febac7e195`:

1. **Corpus path stem extraction in `score.py:verify()`:** `bench/coop_measure.py` records the full registered corpus path (e.g. `"corpora/wikidata.bz2"`) in `sample["file"]`, not the bare stem. `verify()` now asserts `s["file"] in m["files"]`, extracts `Path(s["file"]).stem`, and also validates `verify_s > 0` (`read_s + api_s + verify_s <= wall + 0.0001`) on `-whole` arms.
2. **Physical i9 topology & unlimited-quota verification in `score.py:verify()`:** asserts `machine.env.cores == 10`, `len(machine.env.cpus_allowed) == 20`, and `machine.env.cpu_quota.state == "unlimited"`, ensuring `score.py` cannot promote a run where `pool_workers_here(10, Kernels::detect())` declined 0.5.31 direct placement. `score.py` and `test_score.py` are now included in `carry()`'s frozen list, and `ADVANCE-COMPOSED` additionally checks non-adverse `composed/selfdesc` whole wall and `composed/stock` lent `api_s` (`11/11` `test_score.py`, including synthetic end-to-end `verify()` bundles).
3. **4-way distinct compiled binary guard in `child.sh`:** verifies all four staged fat-LTO child binaries have distinct SHA-256 digests in `manifest` (`sha256sum` uniqueness == 4) and cleans temporary staging/target directories before publishing `$cache`.
4. **Expanded 0.5.31 direct-placement fallback tests (`stage.py`):** added `settled_buffer_reuse_mixed_blocks_and_high_expansion_retry` in `src/placed/contiguous.rs`, verifying `buf.settled_crc` reset across recycled `Buffer`s on mixed Open-settled / non-Open-random / Open-settled streams and exact `Retry -> Raw -> rle::plan -> Buffer::finish` fallback on high-expansion (`> 2*n`) RLE1 blocks.
