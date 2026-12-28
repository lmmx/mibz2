# Frozen Protocol & Kill Rule: `decoder-composition--write-output-once`

- **Claim:** `decoder-composition--write-output-once`
- **Mechanisms:** `hugepage-nt-regcrc-direct-output`, `idle-thread-hugepage-prep-direct-output`
- **Base pin:** `origin/master` @ `21a7b15bc0856cf9a6d7481130f632b470e3d833`
- **Originating rank:** Moonshots Rank 1 (`docs/journal/2026-12-17-moonshots/README.md`: Neon 7 & 8, Carbon 1, Claude 11)
- **Prior work drawn on:**
  - `frontier/deltas/2026-12-17-x4-core-ms-ledger.md` (Arm H: `MADV_HUGEPAGE` alone with cached stores gave `1759.4` vs `1757.7` core-ms — no gain because 2 MiB synchronous zeroing evicted L2 right before write-allocate RFO stores).
  - `research/composition-probes/deferred-tour-writer-cost/README.md` (Arm C/D: 8 KiB staging tile added `+99.5 ms` copy overhead; `_mm_stream_si128` on fresh 4 KiB demand-zero pages regressed `1.0508x` API / `1.0447x` CPU on `JCC-32B` because 4 KiB zeroing left dirty lines in L1/L2).
  - `research/decode-parallel-prefault-output/README.md` (1-thread 4 KiB prefault helper on old append route: i9 wall `0.889x` at 10T, stopped for CPU `1.095x` > `1.02` limit).

## Research Question

Can combining **2 MiB huge pages prepared ahead** (both synchronously and asynchronously on idle hardware threads), **cache-bypassing non-temporal streaming stores** without an 8 KiB staging tile, and **in-register `PCLMULQDQ` CRC-32 folding** in the direct whole-output route (`src/placed/contiguous/budget.rs` + `src/open/out_tail_tour/program.rs` + `src/placed/contiguous.rs`) substantially reduce **inside-API** wall and CPU time on Wikidata ×4 and non-Wikidata corpora across both `default` and `JCC-32B` builds, while measuring memory release (`munmap`/drop) separately and characterising fragmented-memory behaviour?

## Experimental Design (All Out-of-Tree in `research/composition-probes/write-output-once/`)

No edits to `src/` or `Cargo.*` on the research branch. All candidate arms are staged into an isolated build tree from pinned `origin/master` (`21a7b15bc0856cf9a6d7481130f632b470e3d833`) via `stage.py`.

### Arms (all through `decode_parallel` direct whole-output route `attempt_budget`, with fallback charged)

1. **`Q` (Control):** Unchanged `origin/master` (`21a7b15bc0856cf9a6d7481130f632b470e3d833`). Fresh 4 KiB `alloc_zeroed`, normal write-allocate stores, 32 KiB tile CRC readback.
2. **`H` (Huge pages only):** `madvise(MADV_HUGEPAGE)` on the 2 MiB-aligned interior of `dst` before `decode.epoch`, normal stores and normal CRC. Reproduces the `x4-core-ms-ledger` Arm H control.
3. **`N` (Direct NT + in-register CRC on 4 KiB pages):** Zero 8 KiB staging tile. Uses a single 64-byte cache-line accumulator for unaligned/short spans and streams `>= 64 B` `LONG` words (and contiguous `Buffer::finish` literal/settled slices) directly from source -> 4×128-bit `PCLMULQDQ` CRC registers -> `_mm256_stream_si256` into `dst`, with `_mm_sfence()` at block end. Runs on ordinary 4 KiB pages to isolate NT+RegCRC without huge pages.
4. **`HN` (2 MiB huge pages prepared ahead + Direct NT + in-register CRC):** `madvise(MADV_HUGEPAGE)` + synchronous pre-population (`MADV_POPULATE_WRITE`, falling back to 2 MiB stride touch if unsupported) on the 2 MiB-aligned interior of `dst`, paired with Arm `N`'s zero-tile direct NT + in-register `PCLMULQDQ` CRC writer.
5. **`HNA` (Idle-thread async 2 MiB huge-page prep + Direct NT + in-register CRC):** `madvise(MADV_HUGEPAGE)` followed by asynchronous 2 MiB chunk pre-population on dedicated helper/idle hardware thread(s) overlapping `Plan` (with an atomic watermark so `Finish` waits only if it overtakes the prep cursor, never touching an unpopulated 2 MiB page with NT stores), paired with Arm `N`'s writer.

### Measurement Contract

- **Separate accounting (mandatory):** Every run records:
  - `api_ms`: wall time strictly inside `decode_parallel` (from entry through returning `Vec<u8>`, charging allocation, `madvise`, pre-population, thread spawn/join, decode, CRC check, `truncate`/`shrink_to_fit`).
  - `drop_ms`: wall time of `drop(out)` (`munmap`/release) immediately after the API call returns.
  - `total_ms`: `api_ms + drop_ms`.
  - `cpu_s`, `user_s`, `sys_s`, `minflt`, `majflt` strictly inside the API call, plus `drop_sys_s` during `drop(out)`, and `hwm_kib` (peak RSS) + `AnonHugePages` verification.
- **Builds (both mandatory):**
  - `default`: `cargo build --release` (`opt-level=3`, `lto="fat"`, `codegen-units=1`).
  - `JCC-32B`: `RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`.
- **Corpora:**
  - Primary: **Wikidata ×4** (`4 × corpora/wikidata.bz2`, x1 SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `838,800,784 B` decoded).
  - Non-Wikidata: **`text` ×N** (large multi-hundred-MiB prose/text corpus built from `ab gen text`, exercising non-`Program` `Buffer::finish` RLE1/Segmented paths) and **`records` ×N** (structured records corpus).
- **Thread regimes (4-vCPU VM):**
  - `W = 4` (saturated 4 decode workers; for `HNA`, 4 workers + 1 async prep thread).
  - `W = 2` (2 decode workers; for `HNA`, 2 decode workers + 2 idle hardware threads dedicated to async 2 MiB page preparation, modelling 10 workers + 10 idle SMT threads on the i9-10900K).
- **Fragmented-memory test:**
  - Measure `Q`, `H`, `HN`, and `HNA` on Wikidata ×4 after deliberately fragmenting free physical memory with a checkerboard 4 KiB allocation/deallocation pattern (recording `/proc/buddyinfo` order-9 2 MiB free-block counts before and after). Measure both raw `MADV_HUGEPAGE` and compaction-stall behaviour.
- **Pairing:** Interleaved rotated rounds (`n >= 7` for primary sweeps, `n >= 5` for secondary/fragmented sweeps), fresh `Vec<u8>` allocation every round, reporting medians and paired 95% order-statistic / bootstrap CIs.
- **Exactness & Safety Gate (before any timing):**
  - 100% byte-exact output against `mibz2::decode` across Wikidata ×4, `text`, `records`, and unit tests.
  - 100% block CRC and combined CRC verification.
  - 100% malformed-input error parity across truncations, mid-stream bit-flips, and CRC flips.
  - All `unsafe` blocks documented with B5 invariants; zero edits to `src/` on master.

## Frozen Kill Rule

- **CLEAR (eligible to register a bounded i9 cooperative run behind existing i9 work):**
  At least one candidate (`HN` or `HNA`) must satisfy **ALL** of:
  1. On fresh Wikidata ×4 (`W = 4`, or `W = 2 + 2 idle prep` vs `W = 2` control for `HNA`), inside-API median wall time **`api_ms <= 0.94 × Q`** (≥ 6% inside-API speedup) with paired 95% CI upper bound **`< 0.98`** in **BOTH** `default` AND `JCC-32B` builds;
  2. Inside-API total CPU (`user_s + sys_s`) **`<= 1.02 × Q`** in **BOTH** `default` AND `JCC-32B` builds;
  3. On non-Wikidata corpora (`text`, `records`), no `JCC-32B` inside-API wall regression worse than **`1.03 × Q`**;
  4. Under fragmented RAM, either no catastrophic stall (`api_ms <= 1.20 × Q`) or a verified runtime guard that prevents compaction stalls without regressing unfragmented speed;
  5. 100% byte-exactness, CRC verification, and malformed-input parity.
- **KILL (STOP — do NOT register an i9 run):**
  If neither `HN` nor `HNA` clears `api_ms <= 0.94 × Q` (CI upper `< 0.98`) in **both** `default` and `JCC-32B` builds on fresh Wikidata ×4, OR if inside-API CPU exceeds `1.02 × Q` on both candidates in either build, OR if the observed speedup lives only in `drop_ms` (`munmap`) while inside-API `api_ms > 0.97 × Q`.
